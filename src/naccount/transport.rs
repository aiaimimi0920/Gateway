//! Bounded HTTPS client for NAccount OIDC discovery, JWKS, token, userinfo, and revocation.
use super::oidc::DiscoveryMetadata;
use crate::error::GatewayError;
use futures::StreamExt;
use serde_json::Value;
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 65_536;

fn is_loopback_http(url: &reqwest::Url) -> bool {
    url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

fn validate_endpoint_url(raw: &str) -> Result<reqwest::Url, GatewayError> {
    let parsed = reqwest::Url::parse(raw).map_err(|_| {
        GatewayError::service_unavailable("Invalid NAccount endpoint URL")
            .with_code("naccount_discovery_invalid")
    })?;
    let allowed_scheme = if cfg!(test) {
        parsed.scheme() == "https" || is_loopback_http(&parsed)
    } else {
        parsed.scheme() == "https"
    };
    if !allowed_scheme || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(
            GatewayError::service_unavailable("Refusing insecure NAccount endpoint URL")
                .with_code("naccount_discovery_invalid"),
        );
    }
    Ok(parsed)
}

fn build_client(target: &reqwest::Url) -> Result<reqwest::Client, GatewayError> {
    let base = reqwest::Client::builder()
        .user_agent("Gateway-NAccount/2")
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none());
    let configured = if is_loopback_http(target) {
        base.no_proxy()
    } else {
        crate::http_client::proxy_settings::reqwest(
            base,
            crate::http_client::proxy_settings::active(),
        )
    };
    configured.build().map_err(|_| {
        GatewayError::service_unavailable("NAccount network client unavailable")
            .with_code("naccount_network_unavailable")
    })
}

async fn read_bounded_json(response: reqwest::Response) -> Result<Value, GatewayError> {
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        let mut err = if status == 400 || status == 401 {
            GatewayError::unauthorized("NAccount rejected credentials")
        } else {
            GatewayError::service_unavailable("NAccount service unavailable")
        };
        err.http_status = Some(status);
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

pub(super) async fn fetch_discovery(issuer: &str) -> Result<DiscoveryMetadata, GatewayError> {
    let url = validate_endpoint_url(&format!("{issuer}/.well-known/openid-configuration"))?;
    let response = build_client(&url)?.get(url).send().await.map_err(|_| {
        GatewayError::service_unavailable("Cannot reach NAccount OIDC discovery endpoint")
            .with_code("naccount_network_unavailable")
    })?;
    let doc = read_bounded_json(response).await?;
    DiscoveryMetadata::parse(issuer, &doc)
}

pub(super) async fn fetch_jwks(jwks_uri: &str) -> Result<Value, GatewayError> {
    let url = validate_endpoint_url(jwks_uri)?;
    let response = build_client(&url)?.get(url).send().await.map_err(|_| {
        GatewayError::service_unavailable("Cannot reach NAccount JWKS endpoint")
            .with_code("naccount_network_unavailable")
    })?;
    read_bounded_json(response).await
}

pub(super) async fn exchange_token(
    token_endpoint: &str,
    params: &[(&str, &str)],
) -> Result<Value, GatewayError> {
    let url = validate_endpoint_url(token_endpoint)?;
    let response = build_client(&url)?
        .post(url)
        .form(params)
        .send()
        .await
        .map_err(|_| {
            GatewayError::service_unavailable("Cannot reach NAccount token endpoint")
                .with_code("naccount_network_unavailable")
        })?;
    read_bounded_json(response).await
}

pub(super) async fn fetch_profile(
    userinfo_endpoint: &str,
    access_token: &str,
) -> Result<Value, GatewayError> {
    let url = validate_endpoint_url(userinfo_endpoint)?;
    let response = build_client(&url)?
        .get(url)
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
    revocation_endpoint: &str,
    client_id: &str,
    refresh_token: &str,
) -> bool {
    let Ok(url) = validate_endpoint_url(revocation_endpoint) else {
        return false;
    };
    let Ok(http) = build_client(&url) else {
        return false;
    };
    http.post(url)
        .basic_auth(client_id, Some(""))
        .form(&[
            ("token", refresh_token),
            ("token_type_hint", "refresh_token"),
        ])
        .send()
        .await
        .is_ok_and(|res| res.status().is_success())
}
