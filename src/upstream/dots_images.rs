//! Fixed Codex images transport, not an ASB fallback and not an arbitrary media downloader.
use crate::{
    error::GatewayError,
    protocol::{canonical::CanonicalRelayRequest, dots},
    routing::candidate::ProviderAccountPayload,
};
use serde_json::Value;
use std::time::Duration;
#[path = "dots_images_response.rs"]
mod response;
pub(crate) use response::usage;

pub(crate) async fn execute(
    http: &rquest::Client,
    timeout: Duration,
    payload: &ProviderAccountPayload,
    request: &CanonicalRelayRequest,
    model: &str,
) -> Result<Value, GatewayError> {
    #[cfg(not(feature = "line-dots-cloud-session-api"))]
    {
        let _ = (http, timeout, payload, request, model);
        Err(dots::unsupported())
    }
    #[cfg(feature = "line-dots-cloud-session-api")]
    {
        execute_at(
            http,
            timeout,
            payload,
            request,
            model,
            "https://chatgpt.com",
        )
        .await
    }
}

#[cfg(feature = "line-dots-cloud-session-api")]
async fn execute_at(
    http: &rquest::Client,
    timeout: Duration,
    payload: &ProviderAccountPayload,
    request: &CanonicalRelayRequest,
    model: &str,
    origin: &str,
) -> Result<Value, GatewayError> {
    tokio::time::timeout(
        timeout,
        transaction(http, timeout, payload, request, model, origin),
    )
    .await
    .map_err(|_| {
        let mut error = dots::stop(
            GatewayError::server_error("Dots image transaction timed out; it was not replayed.")
                .with_code("dots_images_timeout"),
        );
        error.http_status = Some(504);
        error
    })?
}

#[cfg(feature = "line-dots-cloud-session-api")]
async fn transaction(
    http: &rquest::Client,
    timeout: Duration,
    payload: &ProviderAccountPayload,
    request: &CanonicalRelayRequest,
    model: &str,
    origin: &str,
) -> Result<Value, GatewayError> {
    use std::sync::{Arc, LazyLock};
    static REQUESTS: LazyLock<Arc<tokio::sync::Semaphore>> =
        LazyLock::new(|| Arc::new(tokio::sync::Semaphore::new(4)));
    let prepared = dots::images::prepare(request, model)?;
    dots::validate(payload)?;
    if payload.api_key.is_empty() {
        return Err(dots::stop(GatewayError::unauthorized(
            "Dots 缺少 Access Token。",
        )));
    }
    // Bound complete response bodies and decodes, not just individual network chunks.
    let _permit = REQUESTS.clone().try_acquire_owned().map_err(|_| {
        dots::stop(
            GatewayError::service_unavailable("Dots image requests are busy.")
                .with_code("dots_image_workers_busy"),
        )
    })?;
    super::dots_input_images::validate_images(prepared.images).await?;
    let payload_bytes = serde_json::to_vec(&prepared.body).map_err(|_| dots::unsupported())?;
    let len = payload_bytes.len();
    let one_shot =
        futures::stream::once(
            async move { Ok::<_, std::io::Error>(bytes::Bytes::from(payload_bytes)) },
        );
    let mut builder = http
        .post(format!("{origin}{}", prepared.path))
        .default_headers(false)
        .redirect(rquest::redirect::Policy::none())
        .timeout(timeout)
        .bearer_auth(&payload.api_key)
        .header("X-OpenAI-Product-Sku", "codex")
        .header("originator", "Codex Desktop")
        .header("User-Agent", "neuro-gateway-dots/1")
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("Content-Length", len.to_string())
        .body(rquest::Body::wrap_stream(one_shot));
    if let Some((_, account)) = payload
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("chatgpt-account-id"))
    {
        builder = builder.header("ChatGPT-Account-Id", account);
    }
    let upstream = builder.send().await.map_err(|e| {
        dots::stop(crate::error::classify_network_error(
            &e,
            Some(dots::ADAPTER),
        ))
    })?;
    if !upstream.status().is_success() {
        return Err(dots::stop(
            super::response_error::classify_response_error(
                upstream,
                dots::ADAPTER,
                "Dots image request failed",
            )
            .await,
        ));
    }
    let text = crate::protocol::upstream_body::collect_bounded_upstream_text_with_limit(
        upstream,
        "Dots images",
        32 * 1024 * 1024,
    )
    .await
    .map_err(dots::stop)?;
    let value = serde_json::from_str(&text).map_err(|_| invalid_response())?;
    response::parse(
        value,
        model,
        prepared.count,
        prepared.body.get("output_format").and_then(Value::as_str),
    )
    .await
}

#[cfg(feature = "line-dots-cloud-session-api")]
use response::invalid_response;
#[cfg(all(test, feature = "line-dots-cloud-session-api"))]
#[path = "dots_images_tests.rs"]
mod tests;
