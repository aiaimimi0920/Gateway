//! Bounded HTTPS client for NAccount OAuth2 token, userinfo, and revocation endpoints.
use crate::error::GatewayError;
use futures::StreamExt;
use serde_json::Value;
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 65_536;

fn build_client() -> Result<reqwest::Client, GatewayError> {
    reqwest::Client::builder()
        .user_agent("Gateway-NAccount/1")
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| {
            GatewayError::service_unavailable("NAccount network client unavailable")
                .with_code("naccount_network_unavailable")
        })
}

async fn read_bounded_json(response: reqwest::Response) -> Result<Value, GatewayError> {
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        let err = if status == 400 || status == 401 {
            GatewayError::unauthorized("NAccount rejected credentials")
        } else {
            GatewayError::service_unavailable("NAccount service unavailable")
        };
        return Err(err.with_code("naccount_request_rejected"));
    }
    let mut bytes = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| {
            GatewayError::service_unavailable("NAccount network read failed")
                .with_code("naccount_network_unavailable")
        })?;
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(
                GatewayError::server_error("NAccount response exceeded budget")
                    .with_code("naccount_response_invalid"),
            );
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| {
        GatewayError::server_error("NAccount response is not valid JSON")
            .with_code("naccount_response_invalid")
    })
}

pub(super) async fn exchange_token(
    issuer: &str,
    params: &[(&str, &str)],
) -> Result<Value, GatewayError> {
    let response = build_client()?
        .post(format!("{issuer}/oauth2/v1/token"))
        .form(params)
        .send()
        .await
        .map_err(|_| {
            GatewayError::service_unavailable("Cannot reach NAccount token endpoint")
                .with_code("naccount_network_unavailable")
        })?;
    read_bounded_json(response).await
}

pub(super) async fn fetch_profile(issuer: &str, access_token: &str) -> Result<Value, GatewayError> {
    let response = build_client()?
        .get(format!("{issuer}/oauth2/v1/userinfo"))
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|_| {
            GatewayError::service_unavailable("Cannot reach NAccount userinfo endpoint")
                .with_code("naccount_network_unavailable")
        })?;
    read_bounded_json(response).await
}

pub(super) async fn revoke_refresh_token(
    issuer: &str,
    client_id: &str,
    refresh_token: &str,
) -> bool {
    let Ok(http) = build_client() else {
        return false;
    };
    http.post(format!("{issuer}/oauth2/v1/revoke"))
        .basic_auth(client_id, Some(""))
        .form(&[
            ("token", refresh_token),
            ("token_type_hint", "refresh_token"),
        ])
        .send()
        .await
        .is_ok_and(|res| res.status().is_success())
}
