use super::{console_request_context, json_with_no_store, required_console_management_token};
use crate::{
    error::GatewayError, http::extractors::OptionalBearerToken, model_availability, state::AppState,
};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::HeaderMap,
    response::Response,
};
use serde::Deserialize;
use std::{net::SocketAddr, sync::Arc};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    model: String,
    action: Action,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Probe,
    Reset,
}

pub async fn get_model_availability(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    Ok(json_with_no_store(
        serde_json::json!({"models":model_availability::status(&state).await?}),
    ))
}

pub async fn manage_model_availability(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    http: Request,
) -> Result<Response, GatewayError> {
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
    let invalid =
        || GatewayError::bad_request("Expected a text model ID and probe or reset action");
    let bytes = axum::body::to_bytes(http.into_body(), 2048)
        .await
        .map_err(|_| invalid())?;
    let cmd: Command = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    model_availability::manage(&state, &cmd.model, matches!(cmd.action, Action::Reset)).await?;
    Ok(json_with_no_store(serde_json::json!({"ok":true})))
}
