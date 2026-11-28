//! AMD Radeon Cloud Token Factory (`rc-...`) official API channel.
//! Fixed HTTPS target with `/v1/chat/completions`, stateless `/v1/responses` bridge,
//! native `/v1/messages`, and read-only `pts` usage lookup.
pub(crate) mod chat;
pub(crate) mod messages;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(all(test, feature = "line-amd-radeon-official-api"))]
mod tests;
pub(crate) mod usage;
#[cfg(all(test, feature = "line-amd-radeon-official-api"))]
mod wire_tests;

use crate::protocol::{
    call_flow::*,
    canonical::{CanonicalRelayRequest, EndpointKind},
};
use crate::{
    error::{FallbackHint, GatewayError},
    routing::candidate::ProviderAccountPayload,
    upstream::common::RequestPlan,
};

pub const PRESET: &str = "amd-radeon-api";
pub const PROFILE: &str = "amd_radeon";
pub const AUTH_MODE: &str = "amd_radeon_api_key";
pub const BASE: &str = "https://developer.amd.com.cn/radeon/api/v1";
pub const SOURCE: &str = "https://developer.amd.com.cn/radeon/api/v1/models";
pub const USAGE_URL: &str = "https://developer.amd.com.cn/radeon/api/v1/usage?include_recent=false";
pub const ANTHROPIC_VERSION: &str = "2023-06-01";

pub fn owns_payload(payload: &ProviderAccountPayload) -> bool {
    payload.auth_mode.as_deref() == Some(AUTH_MODE)
}

pub(crate) fn abort_bad_request(code: &'static str, message: impl Into<String>) -> GatewayError {
    let message = message.into();
    let mut error = GatewayError::bad_request(message.clone()).with_code(code);
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort { reason: message };
    error
}

pub(crate) fn invalid() -> GatewayError {
    abort_bad_request(
        "invalid_amd_radeon_api",
        "Invalid AMD Radeon Token Factory configuration, rc- API key, or unsupported endpoint.",
    )
}

pub fn valid_key(key: &str) -> bool {
    key.starts_with("rc-")
        && key.len() >= 4
        && key.len() <= 16_384
        && key.bytes().all(|b| b.is_ascii_graphic())
}

pub fn chat_model(id: &str) -> bool {
    let trimmed = id.trim();
    !trimmed.is_empty()
        && !matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "mineru2.5-pro" | "omnivoice" | "clef" | "d3" | "d3-flash"
        )
}

pub(crate) fn catalog_accepts_item(item: &serde_json::Value) -> bool {
    item["id"].as_str().is_some_and(chat_model)
        && item
            .pointer("/architecture/output_modalities")
            .and_then(serde_json::Value::as_array)
            .is_none_or(|mods| mods.iter().any(|m| m.as_str() == Some("text")))
}

pub(crate) fn default_thinking_model(id: &str) -> bool {
    matches!(id, "Qwen3.8-27B" | "GLM-5.3-Flash" | "MiMo-V2.6-Flash")
}

pub fn validate(payload: &ProviderAccountPayload, adapter: &str) -> Result<(), GatewayError> {
    if !owns_payload(payload) {
        return Ok(());
    }
    crate::implementation_lines::ensure_payload_compiled(payload)?;
    if payload.base_url.trim_end_matches('/') != BASE
        || adapter != "openai_compatible"
        || (!payload.api_key.is_empty() && !valid_key(&payload.api_key))
        || payload.adapter != adapter
        || payload.auth_header_name.is_some()
        || payload.auth_token.is_some()
        || payload.session_auth.is_some()
        || payload.keepalive.is_some()
        || !payload.headers.is_empty()
        || payload.extra_body.as_ref().is_some_and(|v| !v.is_empty())
        || !payload.discovered_protocols.is_empty()
        || payload
            .execution_mode
            .is_some_and(|m| m != crate::routing::candidate::ProviderExecutionMode::DirectHttp)
        || payload.endpoint_execution_modes.as_ref().is_some_and(|m| {
            m.values()
                .any(|v| *v != crate::routing::candidate::ProviderExecutionMode::DirectHttp)
        })
        || !matches!(
            payload.request_client_profile,
            None | Some(crate::protocol::request_profile::RequestClientProfile::Auto)
        )
        || payload.call_flow.is_some_and(|f| {
            !matches!(f.call_adapter, CallAdapter::Auto | CallAdapter::Openai)
                || f.fingerprint_adapter != FingerprintAdapter::Auto
                || !matches!(
                    f.special_adapter,
                    SpecialAdapter::Auto | SpecialAdapter::None
                )
        })
        || payload
            .chat_completions_path
            .as_deref()
            .is_some_and(|p| p != "/chat/completions")
        || [
            &payload.responses_path,
            &payload.messages_path,
            &payload.completions_path,
            &payload.embeddings_path,
            &payload.audio_transcriptions_path,
            &payload.audio_speech_path,
            &payload.search_path,
            &payload.fetch_path,
            &payload.research_path,
            &payload.balance_path,
        ]
        .iter()
        .any(|p| p.is_some())
    {
        return Err(invalid());
    }
    Ok(())
}

pub(crate) fn validate_declaration(
    cfg: &crate::routing::config::ProviderConfigYaml,
) -> anyhow::Result<()> {
    if cfg.preset.as_deref() != Some(PRESET)
        && cfg.auth_mode.as_deref() != Some(AUTH_MODE)
        && !cfg
            .credentials
            .iter()
            .any(|c| c.auth_mode.as_deref() == Some(AUTH_MODE))
    {
        return Ok(());
    }
    anyhow::ensure!(
        cfg.base_url.trim_end_matches('/') == BASE
            && cfg.auth_mode.as_deref().is_none_or(|m| m == AUTH_MODE)
            && cfg.credentials.iter().all(|c| c.refresh_token.is_none()
                && c.auth_mode.as_deref().is_none_or(|m| m == AUTH_MODE)
                && c.api_key.as_deref().is_none_or(valid_key)
                && c.base_url
                    .as_deref()
                    .is_none_or(|b| b.trim_end_matches('/') == BASE)),
        "AMD Radeon Token Factory identity, rc- key format, and official endpoint cannot be overridden."
    );
    Ok(())
}

pub fn validate_request(
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
) -> Result<(), GatewayError> {
    if !owns_payload(payload) {
        return Ok(());
    }
    if !matches!(
        req.endpoint_kind,
        EndpointKind::ChatCompletions | EndpointKind::Messages | EndpointKind::Responses
    ) || req.previous_response_id.is_some()
        || req
            .raw_body
            .get("conversation")
            .is_some_and(|v| !v.is_null())
        || req.raw_body.get("store").is_some_and(|v| v == true)
        || req.raw_body.get("background").is_some_and(|v| v == true)
        || req.tools.iter().any(|tool| tool.tool_type != "function")
    {
        return Err(invalid());
    }
    if req.endpoint_kind == EndpointKind::ChatCompletions
        && req
            .raw_body
            .get("reasoning_effort")
            .is_some_and(|v| !v.is_null())
        && req.raw_body.get("reasoning").is_some_and(|v| !v.is_null())
    {
        return Err(abort_bad_request(
            "amd_radeon_conflicting_reasoning_controls",
            "AMD Radeon Chat Completions rejects combining reasoning_effort and reasoning.",
        ));
    }
    Ok(())
}

pub fn validate_plan(
    payload: &ProviderAccountPayload,
    plan: &RequestPlan,
) -> Result<(), GatewayError> {
    if !owns_payload(payload) {
        return Ok(());
    }
    validate(payload, payload.canonical_adapter())?;
    let body = plan.body.as_ref().ok_or_else(invalid)?;
    let path = match plan.response_kind {
        EndpointKind::ChatCompletions => "/chat/completions",
        EndpointKind::Messages => "/messages",
        _ => return Err(invalid()),
    };
    if plan.url.strip_prefix(BASE) != Some(path)
        || plan.method != rquest::Method::POST
        || !plan.query.is_empty()
        || !valid_key(&payload.api_key)
        || !body["model"]
            .as_str()
            .is_some_and(|id| !id.is_empty() && chat_model(id))
    {
        return Err(invalid());
    }
    Ok(())
}

pub fn finalize_headers(
    payload: &ProviderAccountPayload,
    plan: &RequestPlan,
    headers: &mut rquest::header::HeaderMap,
) -> Result<(), GatewayError> {
    if !owns_payload(payload) {
        return Ok(());
    }
    validate_plan(payload, plan)?;
    headers.clear();
    let mut bearer = rquest::header::HeaderValue::from_str(&format!("Bearer {}", payload.api_key))
        .map_err(|_| invalid())?;
    bearer.set_sensitive(true);
    headers.insert(rquest::header::AUTHORIZATION, bearer);
    if plan.response_kind == EndpointKind::Messages {
        let mut x_api_key =
            rquest::header::HeaderValue::from_str(&payload.api_key).map_err(|_| invalid())?;
        x_api_key.set_sensitive(true);
        headers.insert("x-api-key", x_api_key);
        headers.insert(
            "anthropic-version",
            rquest::header::HeaderValue::from_static(ANTHROPIC_VERSION),
        );
    }
    headers.insert(
        "content-type",
        rquest::header::HeaderValue::from_static("application/json"),
    );
    headers.insert(
        "user-agent",
        rquest::header::HeaderValue::from_static("NeuroGateway/AmdRadeon"),
    );
    headers.insert(
        "accept",
        rquest::header::HeaderValue::from_static(
            if plan.body.as_ref().is_some_and(|b| b["stream"] == true) {
                "text/event-stream"
            } else {
                "application/json"
            },
        ),
    );
    Ok(())
}

pub(crate) fn families() -> Vec<String> {
    use crate::protocol::registry::*;
    vec![
        OPENAI_CHAT_FAMILY.into(),
        OPENAI_RESPONSES_FAMILY.into(),
        ANTHROPIC_MESSAGES_FAMILY.into(),
    ]
}

pub(crate) fn native_selected(payload: &ProviderAccountPayload, endpoint: EndpointKind) -> bool {
    owns_payload(payload)
        && matches!(
            endpoint,
            EndpointKind::ChatCompletions | EndpointKind::Messages
        )
}

pub(crate) async fn execute_native(
    client: &crate::upstream::client::UpstreamClient,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<serde_json::Value, GatewayError> {
    let plan = match req.endpoint_kind {
        EndpointKind::ChatCompletions => {
            crate::upstream::client::UpstreamClient::build_request_plan(payload, req, model, false)?
        }
        EndpointKind::Messages => messages::plan(payload, req, model, false)?,
        _ => return Err(invalid()),
    };
    let response = client
        .send_profiled_plan(payload, &plan, rquest::header::HeaderMap::new())?
        .send()
        .await
        .map_err(|_| response_error().with_code("amd_radeon_transport_failed"))?;
    if !response.status().is_success() {
        return Err(crate::upstream::response_error::classify_response_error(
            response,
            PROFILE,
            "AMD Radeon native inference HTTP error",
        )
        .await);
    }
    match req.endpoint_kind {
        EndpointKind::ChatCompletions => chat::read_native(response).await,
        EndpointKind::Messages => messages::read(response).await,
        _ => unreachable!("AMD Radeon native plan accepts only Chat and Messages"),
    }
}

pub(crate) async fn read_response(
    response: rquest::Response,
) -> Result<crate::protocol::canonical::CanonicalRelayResponse, GatewayError> {
    let bytes =
        crate::protocol::upstream_body::collect_bounded_upstream_body(response, "AMD Radeon Chat")
            .await
            .map_err(|_| response_error())?;
    let body = crate::protocol::unique_json::parse(&bytes).map_err(|_| response_error())?;
    crate::protocol::openai::chat_admission::unpack(&body).map_err(|_| response_error())
}

pub(crate) fn response_error() -> GatewayError {
    let mut error =
        GatewayError::server_error("AMD Radeon returned a failed or invalid inference response.")
            .with_code("amd_radeon_response_failed");
    error.http_status = Some(502);
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: "AMD Radeon response received; do not replay inference.".into(),
    };
    error
}

pub(crate) fn stream_error() -> crate::protocol::stream_error::ProtocolStreamError {
    crate::protocol::stream_error::ProtocolStreamError::classified(
        "invalid_amd_radeon_stream: incomplete or invalid Chat stream",
        response_error(),
    )
}
