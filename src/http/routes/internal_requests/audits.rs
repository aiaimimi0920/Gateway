//! Management audit queries and object-storage artifact reads.

use super::super::internal_gateway::assert_management_access;
use super::required_pg_pool;
use crate::db;
use crate::error::GatewayError;
use crate::http::extractors::OptionalBearerToken;
use crate::object_storage::gateway_object_storage;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap as AxumHeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestAuditQuery {
    pub project_id: Option<String>,
    pub route_policy_id: Option<String>,
    pub provider_account_id: Option<String>,
    pub session_id: Option<String>,
    pub api_key_id: Option<String>,
    pub user_credential_id: Option<String>,
    pub access_key_id: Option<String>,
    pub source_access_key_id: Option<String>,
    pub response_id: Option<String>,
    pub protocol_family: Option<String>,
    pub status: Option<String>,
    pub endpoint_kind: Option<String>,
    pub stream: Option<bool>,
    pub error_code: Option<String>,
    pub fallback_eligible: Option<bool>,
    pub artifact_available: Option<bool>,
    pub created_from: Option<String>,
    pub created_to: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    /// Opt-in global retained totals, independent of the recent summary filters.
    pub include_model_totals: Option<bool>,
    pub profile_key: Option<String>,
    pub routing_score_warning_threshold: Option<f64>,
    pub routing_score_critical_threshold: Option<f64>,
    pub degraded_route_warning_threshold: Option<f64>,
    pub degraded_route_critical_threshold: Option<f64>,
    pub saturated_route_warning_threshold: Option<f64>,
    pub saturated_route_critical_threshold: Option<f64>,
    pub breaker_open_route_warning_threshold: Option<f64>,
    pub breaker_open_route_critical_threshold: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptCacheQuery {
    #[serde(flatten)]
    pub filters: RequestAuditQuery,
    pub input_price_per_million: Option<f64>,
    pub bucket_size: Option<String>,
}

pub async fn list_request_audits(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Query(query): Query<RequestAuditQuery>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let offset = query.offset.unwrap_or(0).min(1_000_000);
    let filters = into_filters(query);
    let (requests, total_count) = if let Some(local) = &state.local_runtime {
        local.list_audits_page(&filters, offset).await?
    } else {
        db::list_request_audits_page(required_pg_pool(state.as_ref())?, &filters, offset).await?
    };
    let settled_costs = load_settled_cash_costs(state.as_ref(), &requests).await;
    let enriched: Vec<Value> = requests
        .into_iter()
        .map(|row| {
            let cost_micros = lookup_row_cost(&row, &settled_costs);
            let mut value = serde_json::to_value(row).unwrap_or(Value::Null);
            if let (Some(micros), Value::Object(map)) = (cost_micros, &mut value) {
                map.insert("costMicros".to_string(), Value::from(micros));
            }
            value
        })
        .collect();
    Ok(Json(serde_json::json!({
        "requests": enriched,
        "totalCount": total_count,
    })))
}

pub async fn summarize_request_audits(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Query(query): Query<RequestAuditQuery>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let include_totals = query.include_model_totals.unwrap_or(false);
    let filters = into_filters(query);
    let summary = if let Some(local) = &state.local_runtime {
        db::request_audits::summarize_request_audit_rows(&local.list_audits(&filters).await?)
    } else {
        db::summarize_request_audits(required_pg_pool(state.as_ref())?, &filters).await?
    };
    let retained_model_totals = if include_totals {
        Some(if let Some(local) = &state.local_runtime {
            db::request_model_totals::load_local_retained_model_totals(local).await?
        } else {
            db::request_model_totals::load_retained_model_totals(required_pg_pool(state.as_ref())?)
                .await?
        })
    } else {
        None
    };
    Ok(Json(serde_json::json!({
        "summary": db::request_model_totals::SummaryWithModelTotals { summary, retained_model_totals },
    })))
}

pub async fn list_analysis_samples(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Query(query): Query<RequestAuditQuery>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let samples =
        db::list_analysis_samples(required_pg_pool(state.as_ref())?, &into_filters(query)).await?;
    Ok(Json(serde_json::json!({
        "samples": samples,
    })))
}

pub async fn summarize_analysis(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Query(query): Query<RequestAuditQuery>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let summary =
        db::summarize_analysis(required_pg_pool(state.as_ref())?, &into_filters(query)).await?;
    Ok(Json(serde_json::json!({
        "summary": summary,
    })))
}

pub async fn summarize_prompt_cache(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Query(query): Query<PromptCacheQuery>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let summary = db::summarize_prompt_cache(
        required_pg_pool(state.as_ref())?,
        &into_filters(query.filters),
        query.input_price_per_million,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "summary": summary,
    })))
}

pub async fn get_prompt_cache_trend_report(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Query(query): Query<PromptCacheQuery>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let report = db::get_prompt_cache_trend_report(
        required_pg_pool(state.as_ref())?,
        &into_filters(query.filters),
        query.input_price_per_million,
        query.bucket_size.as_deref(),
    )
    .await?;
    Ok(Json(serde_json::json!({
        "report": report,
    })))
}

pub async fn get_request_audit_by_id(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Path(request_audit_id): Path<String>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let request_audit = db::get_request_audit(
        required_pg_pool(state.as_ref())?,
        Some(request_audit_id.trim()),
        None,
    )
    .await?
    .ok_or_else(|| GatewayError::not_found("Gateway request audit 不存在"))?;
    Ok(Json(serde_json::json!({
        "requestAudit": request_audit,
    })))
}

pub async fn get_request_audit_by_response_id(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Path(response_id): Path<String>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let request_audit = db::get_request_audit(
        required_pg_pool(state.as_ref())?,
        None,
        Some(response_id.trim()),
    )
    .await?
    .ok_or_else(|| GatewayError::not_found("Gateway request audit 不存在"))?;
    Ok(Json(serde_json::json!({
        "requestAudit": request_audit,
    })))
}

pub async fn get_request_artifacts_by_id(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Path(request_audit_id): Path<String>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let request_audit = db::get_request_audit(
        required_pg_pool(state.as_ref())?,
        Some(request_audit_id.trim()),
        None,
    )
    .await?
    .ok_or_else(|| GatewayError::not_found("Gateway request audit 不存在"))?;
    Ok(Json(serde_json::json!({
        "artifacts": build_request_artifacts_view(&request_audit).await,
    })))
}

pub async fn get_request_artifacts_by_response_id(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: AxumHeaderMap,
    Path(response_id): Path<String>,
) -> Result<Json<Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let request_audit = db::get_request_audit(
        required_pg_pool(state.as_ref())?,
        None,
        Some(response_id.trim()),
    )
    .await?
    .ok_or_else(|| GatewayError::not_found("Gateway request audit 不存在"))?;
    Ok(Json(serde_json::json!({
        "artifacts": build_request_artifacts_view(&request_audit).await,
    })))
}

pub(super) fn into_filters(query: RequestAuditQuery) -> db::RequestAuditFilters {
    db::RequestAuditFilters {
        project_id: query.project_id,
        route_policy_id: query.route_policy_id,
        provider_account_id: query.provider_account_id,
        session_id: query.session_id,
        api_key_id: query.api_key_id,
        user_credential_id: query.user_credential_id,
        access_key_id: query.access_key_id,
        source_access_key_id: query.source_access_key_id,
        response_id: query.response_id,
        protocol_family: query.protocol_family,
        status: query.status,
        endpoint_kind: query.endpoint_kind,
        stream: query.stream,
        error_code: query.error_code,
        fallback_eligible: query.fallback_eligible,
        artifact_available: query.artifact_available,
        created_from: query.created_from,
        created_to: query.created_to,
        limit: query.limit,
    }
}

async fn build_request_artifacts_view(request_audit: &db::GatewayRequestAuditView) -> Value {
    let request_artifact = match request_audit.request_artifact_object_key.as_deref() {
        Some(object_key) => read_optional_artifact(object_key).await,
        None => None,
    };
    let response_artifact = match request_audit.response_artifact_object_key.as_deref() {
        Some(object_key) => read_optional_artifact(object_key).await,
        None => None,
    };

    serde_json::json!({
        "requestAudit": request_audit,
        "requestArtifact": request_artifact,
        "responseArtifact": response_artifact,
    })
}

async fn read_optional_artifact(object_key: &str) -> Option<Value> {
    let storage = gateway_object_storage().ok()?;
    storage.read_json(object_key).await.ok()
}

fn candidate_cash_ids(row: &db::GatewayRequestAuditView) -> Vec<&str> {
    let mut ids = Vec::with_capacity(3);
    if let Some(stripped) = row.id.strip_prefix("gw-audit-") {
        if !stripped.is_empty() {
            ids.push(stripped);
        }
    }
    ids.push(row.id.as_str());
    if let Some(stripped) = row.response_id.strip_prefix("gw-audit-") {
        if !stripped.is_empty() && !ids.contains(&stripped) {
            ids.push(stripped);
        }
    }
    ids
}

fn lookup_row_cost(
    row: &db::GatewayRequestAuditView,
    costs: &std::collections::HashMap<String, i64>,
) -> Option<i64> {
    candidate_cash_ids(row)
        .into_iter()
        .find_map(|id| costs.get(id).copied())
}

fn parse_settled_cost(payload: &str) -> Option<i64> {
    let receipt: Value = serde_json::from_str(payload).ok()?;
    (receipt.get("status")?.as_str()? == "settled")
        .then(|| receipt.get("amountMicros")?.as_i64())
        .flatten()
}

async fn load_settled_cash_costs(
    state: &AppState,
    rows: &[db::GatewayRequestAuditView],
) -> std::collections::HashMap<String, i64> {
    let mut keys: Vec<String> = rows
        .iter()
        .flat_map(candidate_cash_ids)
        .map(str::to_owned)
        .collect();
    keys.sort_unstable();
    keys.dedup();
    if keys.is_empty() {
        return std::collections::HashMap::new();
    }
    if let Some(local) = &state.local_runtime {
        let mut builder = sqlx::QueryBuilder::<sqlx::Sqlite>::new(
            "SELECT id, payload FROM gateway_cash_requests WHERE id IN (",
        );
        let mut separated = builder.separated(", ");
        for key in &keys {
            separated.push_bind(key);
        }
        separated.push_unseparated(")");
        let Ok(records) = builder
            .build_query_as::<(String, String)>()
            .fetch_all(&local.pool)
            .await
        else {
            return std::collections::HashMap::new();
        };
        return records
            .into_iter()
            .filter_map(|(id, payload)| Some((id, parse_settled_cost(&payload)?)))
            .collect();
    }
    let Some(pool) = state.pg_pool.as_ref() else {
        return std::collections::HashMap::new();
    };
    let mut builder = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "SELECT id, payload FROM gateway_cash_requests WHERE id IN (",
    );
    let mut separated = builder.separated(", ");
    for key in &keys {
        separated.push_bind(key);
    }
    separated.push_unseparated(")");
    let Ok(records) = builder
        .build_query_as::<(String, String)>()
        .fetch_all(pool)
        .await
    else {
        return std::collections::HashMap::new();
    };
    records
        .into_iter()
        .filter_map(|(id, payload)| Some((id, parse_settled_cost(&payload)?)))
        .collect()
}
