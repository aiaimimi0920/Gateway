//! WorkBuddy uses remote browser approval, not a browser callback into Gateway.
use super::{chatgpt_oauth::authorize, json_with_no_store};
use crate::{
    console::workbuddy_login::Binding, error::GatewayError, http::extractors::OptionalBearerToken,
    state::AppState,
};
use axum::{
    extract::{ConnectInfo, Path, State},
    http::HeaderMap,
    response::Response,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{net::SocketAddr, sync::Arc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Action {
    expected_revision: String,
}

fn reply(session: Value) -> Response {
    json_with_no_store(json!({"session":session}))
}
async fn create(
    State(state): State<Arc<AppState>>,
    info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<Binding>,
) -> Result<Response, GatewayError> {
    let (owner, _) = authorize(&state, &headers, token.as_deref(), info.as_ref(), true)?;
    let session = state
        .lifecycle
        .workbuddy_login
        .create(&state, owner, body)
        .await?;
    Ok(reply(session))
}
async fn read(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let (owner, _) = authorize(&state, &headers, token.as_deref(), info.as_ref(), false)?;
    Ok(reply(
        state.lifecycle.workbuddy_login.owned(&id, &owner)?.view(),
    ))
}
async fn act(
    State(state): State<Arc<AppState>>,
    Path((id, action)): Path<(String, String)>,
    info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<Action>,
) -> Result<Response, GatewayError> {
    let (owner, _) = authorize(&state, &headers, token.as_deref(), info.as_ref(), true)?;
    let session = state.lifecycle.workbuddy_login.owned(&id, &owner)?;
    Ok(reply(session.act(
        &state,
        &body.expected_revision,
        &action,
    )?))
}
async fn no_store(mut response: Response) -> Response {
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}
const ROOT: &str = "/v1/internal/gateway/console/workbuddy-auth-sessions";
pub(crate) fn mount(router: Router<Arc<AppState>>) -> Router<Arc<AppState>> {
    router.merge(
        Router::new()
            .route(ROOT, post(create))
            .route(&format!("{ROOT}/:id"), get(read))
            .route(&format!("{ROOT}/:id/:action"), post(act))
            .layer(axum::extract::DefaultBodyLimit::max(16 * 1024))
            .layer(axum::middleware::map_response(no_store)),
    )
}
#[cfg(all(test, feature = "runtime-defaults"))]
mod tests;
