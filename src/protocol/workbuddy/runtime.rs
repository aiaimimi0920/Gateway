use super::{headers, plan, response, Region};
use crate::{
    error::{classify_upstream_error, retry_after_from_headers, GatewayError},
    protocol::canonical::{CanonicalRelayRequest, CanonicalRelayResponse},
    routing::candidate::ProviderAccountPayload,
    upstream::{
        client::UpstreamClient,
        response_types::{NativeEventStream, UpstreamStreamingResponse},
    },
};
use rquest::header::{HeaderMap, HeaderValue};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn chat_headers(
    region: Region,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
) -> Result<HeaderMap, GatewayError> {
    let mut out = headers(region, &payload.api_key)?;
    for (name, value) in [
        ("content-type", "application/json"),
        ("x-private-data", "true"),
        ("x-agent-intent", "craft"),
        ("x-agent-type", "main"),
        ("x-agent-runtime", "local-agent"),
        ("x-agent-purpose", "conversation"),
    ] {
        out.insert(name, HeaderValue::from_static(value));
    }
    if region == Region::Cn {
        out.insert("x-agent-core", HeaderValue::from_static("agent-cli"));
    }
    // Never send the raw caller's session/user field or let a caller choose an account header.
    let conversation = match req
        .explicit_session_key
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        Some(key) => {
            let mut digest = Sha256::new();
            digest.update(region.id());
            digest.update([0]);
            digest.update(out["x-user-id"].as_bytes());
            digest.update([0]);
            digest.update(key.as_bytes());
            let mut bytes = [0; 16];
            bytes.copy_from_slice(&digest.finalize()[..16]);
            uuid::Builder::from_random_bytes(bytes).into_uuid()
        }
        None => Uuid::new_v4(),
    };
    let turn = Uuid::new_v4().simple().to_string();
    let message = Uuid::new_v4().simple().to_string();
    for (name, id) in [
        ("x-conversation-id", conversation.to_string()),
        ("x-conversation-request-id", turn.clone()),
        ("x-root-request-id", turn),
        ("x-conversation-message-id", message.clone()),
        ("x-request-id", message),
    ] {
        out.insert(
            name,
            HeaderValue::from_str(&id).map_err(|_| super::invalid())?,
        );
    }
    Ok(out)
}

async fn send(
    client: &UpstreamClient,
    region: Region,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<NativeEventStream, GatewayError> {
    let plan = plan(region, payload, req, model)?;
    let headers = chat_headers(region, payload, req)?;
    #[cfg(test)]
    let plan = super::tests::transport(plan);
    let response = client
        .send_plan(&plan, headers)
        .default_headers(false)
        .redirect(rquest::redirect::Policy::none())
        .send()
        .await
        .map_err(|_| response::failure().with_code("workbuddy_transport_failed"))?;
    let status = response.status();
    if status.is_client_error() || status.is_server_error() {
        let delay = retry_after_from_headers(response.headers(), std::time::SystemTime::now());
        // An upstream error can echo identity or user content. Keep status and delay only.
        return Err(classify_upstream_error(
            status.as_u16(),
            "WorkBuddy rejected the request",
            Some(region.id()),
        )
        .with_retry_after_ms(delay));
    }
    if status.as_u16() != 200
        || !response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("text/event-stream"))
    {
        return Err(response::failure());
    }
    Ok(response::guard(response.bytes_stream()))
}

pub(crate) async fn execute(
    client: &UpstreamClient,
    region: Region,
    p: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<CanonicalRelayResponse, GatewayError> {
    let stream = send(client, region, p, req, model).await?;
    response::collect(stream, model).await
}
pub(crate) async fn stream(
    client: &UpstreamClient,
    region: Region,
    p: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<UpstreamStreamingResponse, GatewayError> {
    Ok(UpstreamStreamingResponse::NativeEvents(response::live(
        send(client, region, p, req, model).await?,
    )))
}
