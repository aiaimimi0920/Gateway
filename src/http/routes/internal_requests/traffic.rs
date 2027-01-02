//! Unsampled time buckets over retained terminal audits. Only the last hop
//! owns the client bytes. Every attempt owns its own provider and model bytes.
use crate::{
    error::GatewayError,
    http::{extractors::OptionalBearerToken, routes::internal_gateway::assert_management_access},
    state::AppState,
};
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use tokio::sync::Semaphore;

static READS: Semaphore = Semaphore::const_new(2);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Window {
    hours: Option<u16>,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bucket {
    bucket: i64,
    provider: String,
    model: String,
    transport: String,
    upstream_transport: String,
    requests: i64,
    failed: i64,
    cancelled: i64,
    partial: i64,
    incomplete: i64,
    unmeasured: i64,
    responses: i64,
    incremental: i64,
    automatic: i64,
    attempts: i64,
    zstd: i64,
    compression_us: i64,
    client_request_wire_bytes: i64,
    client_request_decoded_bytes: i64,
    upstream_request_wire_bytes: i64,
    upstream_request_decoded_bytes: i64,
    upstream_response_wire_bytes: i64,
    client_response_wire_bytes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Summary {
    hours: u16,
    bucket_seconds: i64,
    truncated: bool,
    rows: Vec<Bucket>,
}

// Both engines support ->> and bigint. Cast aggregate outputs explicitly:
// PostgreSQL sum(bigint) returns numeric, SQLite uses dynamic integer types.
macro_rules! aggregate {
    ($input:literal) => {
        concat!($input, "
        , projected AS (
          SELECT bucket, status, endpoint, traffic, hop, owns,
            coalesce(nullif(hop->>'provider',''), 'unknown') AS provider,
            coalesce(nullif(hop->>'model',''), 'unknown') AS model,
            coalesce(traffic->>'transport','unknown') AS transport,
            coalesce(hop->>'transport','unknown') AS upstream_transport,
            coalesce(traffic->>'termination','') AS termination,
            CASE WHEN traffic IS NULL THEN 0 ELSE owns END AS measured
          FROM expanded
        )
        SELECT bucket, provider, model, transport, upstream_transport,
          cast(sum(measured) as bigint) AS requests,
          cast(sum(CASE WHEN status='failed' AND termination<>'cancelled' THEN measured ELSE 0 END) as bigint) AS failed,
          cast(sum(CASE WHEN status='cancelled' OR termination='cancelled' THEN measured ELSE 0 END) as bigint) AS cancelled,
          cast(sum(CASE WHEN termination IN ('interrupted','partial') OR
            (termination='cancelled' AND cast(traffic->>'clientResponseWireBytes' as bigint)>0)
            THEN measured ELSE 0 END) as bigint) AS partial,
          cast(sum(CASE WHEN cast(traffic->>'incomplete' as text) IN ('1','true') THEN measured ELSE 0 END) as bigint) AS incomplete,
          cast(sum(owns-measured) as bigint) AS unmeasured,
          cast(sum(CASE WHEN endpoint='responses' AND cast(traffic->>'upstreamRequestWireBytes' as bigint)>0
            AND coalesce(cast(traffic->>'compact' as text),'0') NOT IN ('1','true')
            THEN measured ELSE 0 END) as bigint) AS responses,
          cast(sum(CASE WHEN endpoint='responses' AND cast(traffic->>'upstreamRequestWireBytes' as bigint)>0
            AND coalesce(cast(traffic->>'compact' as text),'0') NOT IN ('1','true')
            AND cast(traffic->>'incremental' as text) IN ('1','true') THEN measured ELSE 0 END) as bigint) AS incremental,
          cast(sum(CASE WHEN cast(traffic->>'automatic' as text) IN ('1','true') THEN measured ELSE 0 END) as bigint) AS automatic,
          cast(sum(coalesce(cast(hop->>'count' as bigint), CASE WHEN hop IS NULL THEN 0 ELSE 1 END)) as bigint) AS attempts,
          cast(sum(coalesce(cast(hop->>'zstd' as bigint), CASE WHEN hop->>'requestEncoding'='zstd' THEN 1 ELSE 0 END)) as bigint) AS zstd,
          cast(sum(coalesce(cast(hop->>'compressionUs' as bigint),0)) as bigint) AS compression_us,
          cast(sum(measured * coalesce(cast(traffic->>'clientRequestWireBytes' as bigint),0)) as bigint) AS client_request_wire_bytes,
          cast(sum(measured * coalesce(cast(traffic->>'clientRequestDecodedBytes' as bigint),0)) as bigint) AS client_request_decoded_bytes,
          cast(sum(coalesce(cast(hop->>'requestWireBytes' as bigint),0)) as bigint) AS upstream_request_wire_bytes,
          cast(sum(coalesce(cast(hop->>'requestDecodedBytes' as bigint),0)) as bigint) AS upstream_request_decoded_bytes,
          cast(sum(coalesce(cast(hop->>'responseWireBytes' as bigint),0)) as bigint) AS upstream_response_wire_bytes,
          cast(sum(measured * coalesce(cast(traffic->>'clientResponseWireBytes' as bigint),0)) as bigint) AS client_response_wire_bytes
        FROM projected GROUP BY bucket,provider,model,transport,upstream_transport
        ORDER BY bucket DESC,requests DESC,provider,model,transport,upstream_transport LIMIT 2049")
    };
}

const POSTGRES: &str = aggregate!("
    WITH source AS (
      SELECT (floor(extract(epoch from created_at))::bigint / $1::bigint) * $1::bigint AS bucket,
        status, endpoint_kind AS endpoint, route_trace->'networkTraffic' AS traffic
      FROM gateway_request_audits WHERE created_at >= $2 AND created_at < $3 AND status <> 'running'
    ), expanded AS (
      SELECT bucket, status, endpoint, traffic, h.hop,
        CASE WHEN h.n IS NULL OR h.n=jsonb_array_length(traffic->'attempts') THEN 1 ELSE 0 END AS owns
      FROM source LEFT JOIN LATERAL jsonb_array_elements(traffic->'attempts') WITH ORDINALITY AS h(hop,n) ON true
    )");

const SQLITE: &str = aggregate!("
    WITH source AS (
      SELECT (unixepoch(created) / ?1) * ?1 AS bucket, status,
        json_extract(payload,'$.endpointKind') AS endpoint,
        json_extract(payload,'$.routeTrace.networkTraffic') AS traffic
      FROM request_audits WHERE created >= ?2 AND created < ?3 AND status <> 'running'
    ), expanded AS (
      SELECT bucket, status, endpoint, traffic, h.value AS hop,
        CASE WHEN h.key IS NULL OR h.key+1=json_array_length(traffic,'$.attempts') THEN 1 ELSE 0 END AS owns
      FROM source LEFT JOIN json_each(traffic,'$.attempts') AS h ON true
    )");

pub(crate) async fn summarize(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Query(window): Query<Window>,
) -> Result<Json<Summary>, GatewayError> {
    assert_management_access(&state, token.as_deref(), &headers)?;
    let hours = window.hours.unwrap_or(24);
    if !(1..=744).contains(&hours) {
        return Err(GatewayError::bad_request("hours must be between 1 and 744"));
    }
    let _slot = READS
        .try_acquire()
        .map_err(|_| GatewayError::service_unavailable("Traffic report busy"))?;
    let end = OffsetDateTime::now_utc();
    let start = end - time::Duration::hours(i64::from(hours));
    let bucket_seconds: i64 = match hours {
        1 => 300,
        2..=48 => 3600,
        _ => 86400,
    };
    let read = async {
        if let Some(local) = &state.local_runtime {
            sqlx::query_as::<_, Bucket>(SQLITE)
                .bind(bucket_seconds)
                .bind(start.format(&Rfc3339).expect("UTC timestamp"))
                .bind(end.format(&Rfc3339).expect("UTC timestamp"))
                .fetch_all(&local.read_pool)
                .await
                .map_err(crate::local_runtime::storage_error)
        } else {
            sqlx::query_as::<_, Bucket>(POSTGRES)
                .bind(bucket_seconds)
                .bind(start)
                .bind(end)
                .fetch_all(super::required_pg_pool(&state)?)
                .await
                .map_err(crate::db::map_db_error)
        }
    };
    let mut rows = tokio::time::timeout(std::time::Duration::from_secs(15), read)
        .await
        .map_err(|_| GatewayError::service_unavailable("Traffic report timed out"))??;
    let truncated = rows.len() > 2048;
    rows.truncate(2048);
    Ok(Json(Summary {
        hours,
        bucket_seconds,
        truncated,
        rows,
    }))
}
