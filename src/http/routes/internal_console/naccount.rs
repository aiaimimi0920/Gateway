//! Management-authenticated NAccount session controls and loopback OAuth2 callback.
use super::{console_request_context, json_with_no_store, required_console_management_token};
use crate::{
    error::GatewayError,
    http::{extractors::OptionalBearerToken, lan_sharing::is_local_device},
    naccount::callback_html,
    state::AppState,
};
use axum::{
    extract::{ConnectInfo, OriginalUri, Path, State},
    http::{
        header::{CACHE_CONTROL, CONTENT_TYPE},
        HeaderMap, HeaderValue, StatusCode,
    },
    response::{IntoResponse, Response},
};
use std::{net::SocketAddr, sync::Arc};

pub async fn post_action(
    State(state): State<Arc<AppState>>,
    peer: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Path(action): Path<String>,
) -> Result<Response, GatewayError> {
    let context = console_request_context(&headers, peer.as_ref());
    let token = required_console_management_token(token.as_deref(), &headers)?.to_owned();
    state
        .console_auth
        .authenticate_management_token(&context, &token)?;
    let view = state
        .lifecycle
        .naccount
        .handle_action(&state, action.trim())
        .await?;
    Ok(json_with_no_store(view))
}

pub async fn get_callback(
    State(state): State<Arc<AppState>>,
    peer: Option<ConnectInfo<SocketAddr>>,
    OriginalUri(uri): OriginalUri,
) -> Response {
    if peer.is_some_and(|addr| !is_local_device(addr.0)) {
        return (
            StatusCode::FORBIDDEN,
            "OAuth callback requires local loopback peer",
        )
            .into_response();
    }
    let query = uri.query().unwrap_or("");
    let ok = state
        .lifecycle
        .naccount
        .complete_callback(&state, query)
        .await
        .is_ok();
    let (_, html) = callback_html(ok);
    let mut response = (
        if ok {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        },
        html,
    )
        .into_response();
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
        .headers_mut()
        .insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    response
}
