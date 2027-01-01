//! Management endpoints for Server-mode PostgreSQL route authority status, dry-run diff,
//! transactional migration, and rollback. Never exposes secrets in responses or logs.

use super::internal_console::{console_request_context, required_console_management_token};
use super::internal_gateway::assert_management_access;
use crate::error::GatewayError;
use crate::http::extractors::OptionalBearerToken;
use crate::routing::config::{RouteConfigStore, RouteConfigYaml};
use crate::server_storage::{
    apply_reconciliation, inspect_server_storage_status, preview_reconciliation,
    rollback_reconciliation, ReconcileConflictPolicy, ReconcileRequest,
};
use crate::state::AppState;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStorageReconcileBody {
    /// Optional override: read YAML from the active in-memory snapshot instead of `GATEWAY_ROUTES_FILE`.
    #[serde(default)]
    pub use_active_document: bool,
    #[serde(default)]
    pub conflict_policy: ReconcileConflictPolicy,
    #[serde(default)]
    pub provider_overrides: HashMap<String, String>,
    #[serde(default)]
    pub credential_overrides: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStorageRollbackBody {
    pub backup_id: String,
}

fn require_server_pg(state: &AppState) -> Result<&sqlx::PgPool, GatewayError> {
    if state.local_runtime.is_some() {
        return Err(GatewayError::bad_request(
            "Server storage reconciliation is only supported in Server mode with PostgreSQL",
        )
        .with_code("server_storage_local_mode_unsupported"));
    }
    state.pg_pool.as_ref().ok_or_else(|| {
        GatewayError::service_unavailable("PostgreSQL 尚未配置")
            .with_code("postgres_not_configured")
    })
}

fn load_source_document(
    state: &AppState,
    use_active_document: bool,
) -> Result<(RouteConfigYaml, String), GatewayError> {
    if use_active_document {
        let snap = state.route_config.snapshot();
        return Ok((
            snap.document().clone(),
            format!("active:{}", snap.revision().id()),
        ));
    }
    let path = &state.config.console.routes_file;
    let store = RouteConfigStore::load_from_yaml(path).map_err(|error| {
        GatewayError::bad_request(format!(
            "Failed to read YAML route file '{}': {error}",
            path.display()
        ))
        .with_code("reconcile_source_yaml_invalid")
    })?;
    Ok((
        store.snapshot().document().clone(),
        path.display().to_string(),
    ))
}

pub async fn get_server_storage_status(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let pg_pool = require_server_pg(state.as_ref())?;
    let snap = state.route_config.snapshot();
    let status = inspect_server_storage_status(
        pg_pool,
        &state.config.console.redis_namespace,
        snap.provider_count(),
        snap.revision().id().to_string(),
    )
    .await?;
    Ok(Json(serde_json::json!({ "serverStorage": status })))
}

pub async fn preview_server_storage_reconcile(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<ServerStorageReconcileBody>,
) -> Result<Json<serde_json::Value>, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let pg_pool = require_server_pg(state.as_ref())?;
    let (document, source_label) = load_source_document(state.as_ref(), body.use_active_document)?;
    let request = ReconcileRequest {
        source_label: Some(source_label),
        conflict_policy: body.conflict_policy,
        provider_overrides: body.provider_overrides,
        credential_overrides: body.credential_overrides,
    };
    let report = Box::pin(preview_reconciliation(
        pg_pool,
        &state.config.console.redis_namespace,
        &document,
        &request,
    ))
    .await?;
    Ok(Json(serde_json::json!({ "reconciliation": report })))
}

pub async fn apply_server_storage_reconcile(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<ServerStorageReconcileBody>,
) -> Result<Json<serde_json::Value>, GatewayError> {
    verify_secret_mutation_access(
        state.as_ref(),
        connect_info.as_ref(),
        token.as_deref(),
        &headers,
    )?;
    let pg_pool = require_server_pg(state.as_ref())?;
    let _publication = state.lifecycle.health_control.publication.lock().await;
    let (document, source_label) = load_source_document(state.as_ref(), body.use_active_document)?;
    let request = ReconcileRequest {
        source_label: Some(source_label),
        conflict_policy: body.conflict_policy,
        provider_overrides: body.provider_overrides,
        credential_overrides: body.credential_overrides,
    };
    let report = Box::pin(apply_reconciliation(
        pg_pool,
        &state.redis_pool,
        &state.config.console.redis_namespace,
        &document,
        &request,
    ))
    .await?;
    let _ = Box::pin(crate::server_storage::sync_worker::reconcile_if_behind(
        state.as_ref(),
    ))
    .await;
    Ok(Json(serde_json::json!({ "reconciliation": report })))
}

pub async fn rollback_server_storage_reconcile(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<ServerStorageRollbackBody>,
) -> Result<Json<serde_json::Value>, GatewayError> {
    verify_secret_mutation_access(
        state.as_ref(),
        connect_info.as_ref(),
        token.as_deref(),
        &headers,
    )?;
    let pg_pool = require_server_pg(state.as_ref())?;
    let _publication = state.lifecycle.health_control.publication.lock().await;
    let result = Box::pin(rollback_reconciliation(
        pg_pool,
        &state.redis_pool,
        &state.config.console.redis_namespace,
        body.backup_id.trim(),
    ))
    .await?;
    let _ = Box::pin(crate::server_storage::sync_worker::reconcile_if_behind(
        state.as_ref(),
    ))
    .await;
    Ok(Json(serde_json::json!({ "rollback": result })))
}

fn verify_secret_mutation_access(
    state: &AppState,
    connect_info: Option<&ConnectInfo<SocketAddr>>,
    token: Option<&str>,
    headers: &HeaderMap,
) -> Result<(), GatewayError> {
    let request = console_request_context(headers, connect_info);
    let actor = state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token, headers)?,
    )?;
    let grant = headers
        .get("x-secret-grant")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    state
        .console_auth
        .verify_secret_grant(&request, &actor, grant)
}
