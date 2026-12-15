//! Old local audits contain no response body. Only reuse clean, stopped generations
//! with measured output. An ambiguous last call stays gray, never infer from HTTP 200.
use crate::state::AppState;
use sqlx::Row;
use std::collections::HashSet;

pub(crate) async fn initialize(state: &AppState) -> Result<(), sqlx::Error> {
    let Some(local) = &state.local_runtime else {
        return Ok(());
    };
    let route = state.route_config.snapshot();
    let catalog = route.availability_catalog();
    if catalog.is_empty()
        || sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM model_availability)")
            .fetch_one(&local.read_pool)
            .await?
    {
        return Ok(());
    }
    let rows = sqlx::query("WITH recent AS MATERIALIZED (
        SELECT status,payload FROM request_audits ORDER BY created DESC LIMIT 2048
    ) SELECT json_extract(payload,'$.requestedModel') AS model,
        unixepoch(json_extract(payload,'$.completedAt')) AS at,
        COALESCE(status='completed' AND json_extract(payload,'$.upstreamStatus') BETWEEN 200 AND 299
            AND json_extract(payload,'$.completionTokens')>0
            AND json_extract(payload,'$.routeTrace.canonicalCompletionSemantics')='stop'
            AND json_extract(payload,'$.clientDisconnectedAt') IS NULL,0) AS ok
        FROM recent WHERE status IN ('completed','failed') AND json_valid(payload)
        AND json_extract(payload,'$.endpointKind') IN ('responses','chat_completions','messages','completions')
        ORDER BY at DESC").fetch_all(&local.read_pool).await?;
    let mut seen = HashSet::new();
    let mut tx = local.pool.begin_with("BEGIN IMMEDIATE").await?;
    for row in rows {
        let Some(raw) = row.try_get::<Option<String>, _>("model")? else {
            continue;
        };
        let id = route.availability_id(&raw);
        if !catalog.contains(id) || !seen.insert(id.to_owned()) || !row.try_get::<bool, _>("ok")? {
            continue;
        }
        if let Some(at) = row.try_get::<Option<i64>, _>("at")? {
            sqlx::query("INSERT INTO model_availability(model,last_at) VALUES(?,?) ON CONFLICT(model) DO NOTHING")
                .bind(id).bind(at).execute(&mut *tx).await?;
        }
    }
    tx.commit().await
}
