//! Anthropic Claude native `POST /v1/messages/count_tokens` normalization,
//! lossless wire packing, and response validation.

use rquest::Method;
use serde_json::Value;

use crate::error::GatewayError;
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind, ProtocolFamily};
use crate::routing::candidate::{ProviderAccountPayload, ProviderExecutionMode};
use crate::upstream::common::RequestPlan;

pub fn supports_candidate(payload: &ProviderAccountPayload) -> bool {
    let Ok(flow) = crate::protocol::call_flow::prepare(payload) else {
        return false;
    };
    let resolved = flow.payload.as_ref();
    if flow.call_adapter != "anthropic_compatible" || flow.executor != "direct_http" {
        return false;
    }
    if resolved.resolve_execution_mode(EndpointKind::Messages) != ProviderExecutionMode::DirectHttp
    {
        return false;
    }
    if !crate::protocol::anthropic_messages::owns_payload(resolved) {
        return false;
    }
    if crate::protocol::dim_oauth::business::owns_payload(resolved)
        || crate::protocol::minimax::owns_payload(resolved)
        || crate::protocol::opencode::owns_payload(resolved)
        || crate::protocol::sensenova::owns_payload(resolved)
        || crate::protocol::commandcode::owns_payload(resolved)
        || crate::protocol::lobsterai::owns_payload(resolved)
        || crate::protocol::amd_radeon::owns_payload(resolved)
        || crate::protocol::nous_portal::business::owns_payload(resolved)
        || crate::protocol::agnes::owns_payload(resolved)
        || crate::protocol::quick_oauth::owns_payload(resolved)
        || crate::protocol::sap_aicore::owns_payload(resolved)
        || crate::protocol::mimo::product(resolved).is_some()
        || crate::protocol::workbuddy::region(resolved).is_some()
        || crate::upstream::qwen::official_api::owns_payload(resolved)
    {
        return false;
    }
    !resolved.base_url.trim().is_empty()
}

pub fn normalize_count_tokens(body: Value) -> Result<CanonicalRelayRequest, GatewayError> {
    let Some(obj) = body.as_object() else {
        return Err(GatewayError::bad_request(
            "Anthropic messages/count_tokens body must be a JSON object",
        ));
    };
    if obj.contains_key("stream") {
        return Err(GatewayError::bad_request(
            "Anthropic messages/count_tokens does not accept `stream`",
        ));
    }
    let model = obj
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .ok_or_else(|| GatewayError::bad_request("missing or invalid `model` string"))?
        .to_string();

    let mut canonical = crate::protocol::anthropic::normalize_messages(body)?;
    canonical.protocol_family = ProtocolFamily::Anthropic;
    canonical.endpoint_kind = EndpointKind::Messages;
    canonical.requested_model = Some(model);
    canonical.stream = false;
    Ok(canonical)
}

pub fn build_upstream_plan(
    payload: &ProviderAccountPayload,
    raw_body: &Value,
    upstream_model: &str,
) -> Result<RequestPlan, GatewayError> {
    let flow = crate::protocol::call_flow::prepare(payload)?;
    let payload = flow.payload.as_ref();
    if !supports_candidate(payload) {
        return Err(GatewayError::bad_request(
            "Selected upstream does not support native Anthropic messages/count_tokens",
        )
        .with_code("token_counting_not_supported"));
    }
    let Some(mut map) = raw_body.as_object().cloned() else {
        return Err(GatewayError::bad_request(
            "Anthropic messages/count_tokens body must be a JSON object",
        ));
    };
    map.insert(
        "model".to_string(),
        Value::String(upstream_model.trim().to_string()),
    );
    map.remove("gateway_auto_cache");
    map.remove("neuro_auto_cache");

    let messages_path = payload
        .messages_path
        .as_deref()
        .unwrap_or("/v1/messages")
        .trim_end_matches('/');
    let url = format!(
        "{}{messages_path}/count_tokens",
        payload.base_url.trim_end_matches('/')
    );
    Ok(RequestPlan {
        method: Method::POST,
        url,
        query: Vec::new(),
        body: Some(Value::Object(map)),
        response_kind: EndpointKind::Messages,
    })
}

pub fn validate_response(body: Value) -> Result<Value, GatewayError> {
    let Some(obj) = body.as_object() else {
        return Err(GatewayError::server_error(
            "Upstream Anthropic count_tokens response is not a JSON object",
        )
        .with_code("invalid_count_tokens_response"));
    };
    if obj.get("type").and_then(Value::as_str) == Some("message")
        || obj.get("input_tokens").and_then(Value::as_u64).is_none()
    {
        return Err(GatewayError::server_error(
            "Upstream Anthropic count_tokens response is missing numeric `input_tokens`",
        )
        .with_code("invalid_count_tokens_response"));
    }
    Ok(body)
}
