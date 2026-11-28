//! Read-only Token Factory daily points (`pts`) quota console endpoint.
use super::{console_request_context, json_with_no_store, required_console_management_token};
use crate::{
    error::GatewayError, http::extractors::OptionalBearerToken, protocol::amd_radeon,
    state::AppState,
};
use axum::{
    extract::{ConnectInfo, State},
    http::HeaderMap,
    response::Response,
    Json,
};
use serde::Deserialize;
use std::{net::SocketAddr, sync::Arc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AmdRadeonUsageRequest {
    credential_id: Option<String>,
    provider_id: Option<String>,
    api_key: Option<String>,
}

pub async fn read_amd_radeon_usage(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<AmdRadeonUsageRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-amd-radeon-official-api") {
        return Err(
            GatewayError::conflict("AMD Radeon implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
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
            "AMD Radeon usage lookup requires a matching amd-radeon-api account or rc- key.",
        )
    };
    let key = if let Some(id) = body.credential_id {
        if body.provider_id.is_some() || body.api_key.is_some() {
            return Err(invalid());
        }
        let target = snapshot
            .select_credential_probe_target(&id)
            .ok_or_else(invalid)?;
        if !amd_radeon::owns_payload(&target.payload) {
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
        if provider.preset.as_deref() != Some(amd_radeon::PRESET)
            || provider.base_url.trim_end_matches('/') != amd_radeon::BASE
        {
            return Err(invalid());
        }
        body.api_key.unwrap_or_default()
    };
    let quota = amd_radeon::usage::fetch_usage(&key).await?;
    state
        .console_auth
        .verify_secret_grant(&request, &actor, grant)?;
    Ok(json_with_no_store(serde_json::json!({
        "revision": snapshot.revision().id(),
        "quota": quota,
    })))
}
