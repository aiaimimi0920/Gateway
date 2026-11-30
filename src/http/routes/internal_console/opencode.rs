//! Console official model catalog and OpenCode Go subscription usage endpoints.
use super::nvidia_catalog::{read_catalog, CatalogRequest};
use super::{console_request_context, json_with_no_store, required_console_management_token};
use crate::{
    error::GatewayError, http::extractors::OptionalBearerToken, protocol::opencode,
    provider_discovery::model_catalog::CatalogProvider, state::AppState,
};
use axum::{
    extract::{ConnectInfo, State},
    http::HeaderMap,
    response::Response,
    routing::post,
    Json, Router,
};
use serde::Deserialize;
use std::{net::SocketAddr, sync::Arc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenCodeGoUsageRequest {
    credential_id: Option<String>,
    provider_id: Option<String>,
    api_key: Option<String>,
}

pub(crate) fn mount(router: Router<Arc<AppState>>) -> Router<Arc<AppState>> {
    router
        .route(
            "/v1/internal/gateway/console/opencode-model-catalog",
            post(read_opencode_model_catalog),
        )
        .route(
            "/v1/internal/gateway/console/opencode-go-model-catalog",
            post(read_opencode_go_model_catalog),
        )
        .route(
            "/v1/internal/gateway/console/opencode-go-usage",
            post(read_opencode_go_usage),
        )
}

async fn ensure_compiled() -> Result<(), GatewayError> {
    if !cfg!(feature = "line-opencode-official-api") {
        return Err(
            GatewayError::conflict("OpenCode implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    Ok(())
}

pub async fn read_opencode_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    ensure_compiled().await?;
    read_catalog(
        CatalogProvider::OpenCodeMetered,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_opencode_go_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    ensure_compiled().await?;
    read_catalog(
        CatalogProvider::OpenCodeGo,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_opencode_go_usage(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<OpenCodeGoUsageRequest>,
) -> Result<Response, GatewayError> {
    ensure_compiled().await?;
    let request = console_request_context(&headers, connect_info.as_ref());
    let actor = state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    let grant = headers
        .get("x-secret-grant")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    state
        .console_auth
        .verify_secret_grant(&request, &actor, grant)?;

    let snapshot = state.route_config.snapshot();
    let invalid = || {
        GatewayError::bad_request(
            "OpenCode Go usage lookup requires a matching opencode-go-api account or oc_sk_/sk- key.",
        )
    };
    let key = if let Some(id) = body.credential_id {
        if body.provider_id.is_some() || body.api_key.is_some() {
            return Err(invalid());
        }
        let target = snapshot
            .select_credential_probe_target(&id)
            .ok_or_else(invalid)?;
        if opencode::product(&target.payload) != Some(opencode::Product::Go) {
            return Err(invalid());
        }
        target.payload.api_key
    } else {
        let provider = snapshot
            .document()
            .providers
            .iter()
            .find(|p| Some(p.id.as_str()) == body.provider_id.as_deref())
            .ok_or_else(invalid)?;
        if provider.preset.as_deref() != Some(opencode::GO_PRESET)
            || provider.base_url.trim_end_matches('/') != opencode::GO_BASE
        {
            return Err(invalid());
        }
        body.api_key.unwrap_or_default()
    };
    let usage = opencode::usage::fetch_usage(&key).await?;
    state
        .console_auth
        .verify_secret_grant(&request, &actor, grant)?;
    Ok(json_with_no_store(serde_json::json!({
        "revision": snapshot.revision().id(),
        "usage": usage,
    })))
}
