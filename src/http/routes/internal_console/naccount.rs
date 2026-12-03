//! Management-authenticated NAccount session controls and loopback OAuth2 callback.
use super::{console_request_context, json_with_no_store, required_console_management_token};
use crate::{
    error::GatewayError, http::extractors::OptionalBearerToken, naccount::callback_html,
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
    if !callback_peer_is_loopback(peer.map(|addr| addr.0)) {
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

fn callback_peer_is_loopback(peer: Option<SocketAddr>) -> bool {
    peer.is_some_and(|addr| addr.ip().to_canonical().is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naccount_callback_requires_a_verified_loopback_peer() {
        assert!(!callback_peer_is_loopback(None));
        for (addr, allowed) in [
            ("127.0.0.1:4200", true),
            ("[::1]:4200", true),
            ("[::ffff:127.0.0.1]:4200", true),
            ("192.168.1.1:4200", false),
            ("[::]:4200", false),
        ] {
            assert_eq!(
                callback_peer_is_loopback(Some(addr.parse().unwrap())),
                allowed
            );
        }
    }
}
