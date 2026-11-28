//! Native `/v1/messages` support with honest pre-send 400 rejections for parameters
//! that AMD Radeon Token Factory silently drops or rejects.
use super::*;
use crate::protocol::anthropic;
use serde_json::Value;

const ALLOWED_KEYS: &[&str] = &[
    "model",
    "messages",
    "max_tokens",
    "system",
    "temperature",
    "stream",
    "tools",
    "tool_choice",
    "thinking",
    "output_config",
    "metadata",
];

pub(crate) fn selected(payload: &ProviderAccountPayload, endpoint: EndpointKind) -> bool {
    owns_payload(payload) && endpoint == EndpointKind::Messages
}

fn reject_unsupported_param(detail: &str) -> GatewayError {
    abort_bad_request("amd_radeon_messages_unsupported_parameter", detail)
}

fn check_thinking_budget(value: &Value) -> Result<(), GatewayError> {
    let Some(thinking) = value.get("thinking").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    if !thinking.is_object()
        || thinking.get("budget_tokens").is_some_and(|v| !v.is_null())
        || thinking.get("type").and_then(Value::as_str) == Some("enabled")
    {
        return Err(abort_bad_request(
            "amd_radeon_messages_thinking_budget_unsupported",
            "AMD Radeon Token Factory /v1/messages does not support budget-based extended thinking (thinking.budget_tokens); omit thinking or use output_config.effort.",
        ));
    }
    Ok(())
}

pub(crate) fn plan(
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
    stream: bool,
) -> Result<RequestPlan, GatewayError> {
    validate_request(payload, req)?;
    if req.extra.get("top_p").is_some_and(|v| !v.is_null())
        || req.raw_body.get("top_p").is_some_and(|v| !v.is_null())
    {
        return Err(reject_unsupported_param(
            "AMD Radeon Token Factory /v1/messages does not support top_p (upstream silently drops it).",
        ));
    }
    if req.raw_body.get("top_k").is_some_and(|v| !v.is_null())
        || req.extra.get("top_k").is_some_and(|v| !v.is_null())
    {
        return Err(reject_unsupported_param(
            "AMD Radeon Token Factory /v1/messages does not support top_k (upstream silently drops it).",
        ));
    }
    if req
        .extra
        .get("stop_sequences")
        .is_some_and(|v| !v.is_null())
        || req.extra.get("stop").is_some_and(|v| !v.is_null())
        || req
            .raw_body
            .get("stop_sequences")
            .is_some_and(|v| !v.is_null())
    {
        return Err(reject_unsupported_param(
            "AMD Radeon Token Factory /v1/messages does not support stop_sequences (upstream silently drops it).",
        ));
    }
    check_thinking_budget(&req.raw_body)?;

    let body = crate::protocol::native_text_request::pack(req, model, stream, invalid)?;
    check_thinking_budget(&body)?;
    if body.get("top_p").is_some_and(|v| !v.is_null()) {
        return Err(reject_unsupported_param(
            "AMD Radeon Token Factory /v1/messages does not support top_p.",
        ));
    }
    if body.get("top_k").is_some_and(|v| !v.is_null()) {
        return Err(reject_unsupported_param(
            "AMD Radeon Token Factory /v1/messages does not support top_k.",
        ));
    }
    if body.get("stop_sequences").is_some_and(|v| !v.is_null()) {
        return Err(reject_unsupported_param(
            "AMD Radeon Token Factory /v1/messages does not support stop_sequences.",
        ));
    }
    if let Some(temp) = body.get("temperature").filter(|v| !v.is_null()) {
        let valid = temp
            .as_f64()
            .is_some_and(|t| t.is_finite() && (0.0..=1.0).contains(&t));
        if !valid {
            return Err(reject_unsupported_param(
                "AMD Radeon Token Factory /v1/messages requires temperature between 0 and 1.",
            ));
        }
    }
    if body.get("mcp_servers").is_some_and(|v| !v.is_null()) {
        return Err(reject_unsupported_param(
            "AMD Radeon Token Factory /v1/messages does not support mcp_servers.",
        ));
    }
    if let Some(obj) = body.as_object() {
        if let Some(unknown) = obj.keys().find(|k| !ALLOWED_KEYS.contains(&k.as_str())) {
            return Err(reject_unsupported_param(&format!(
                "AMD Radeon Token Factory /v1/messages does not support parameter '{unknown}' (upstream silently drops unlisted fields)."
            )));
        }
    }
    if body.get("tools").is_some_and(|tools| {
        !tools.is_null()
            && tools.as_array().is_none_or(|items| {
                items.iter().any(|tool| {
                    !tool.get("type").is_none_or(|kind| kind == "custom")
                        || !tool["name"]
                            .as_str()
                            .is_some_and(|name| !name.trim().is_empty())
                        || !tool["input_schema"].is_object()
                })
            })
    }) {
        return Err(invalid());
    }
    validate_media_blocks(&body)?;
    let plan = RequestPlan {
        method: rquest::Method::POST,
        url: format!("{BASE}/messages"),
        query: vec![],
        body: Some(body),
        response_kind: EndpointKind::Messages,
    };
    validate_plan(payload, &plan)?;
    Ok(plan)
}

fn validate_media_blocks(body: &Value) -> Result<(), GatewayError> {
    fn parts(value: &Value) -> impl Iterator<Item = &Value> {
        value.as_array().into_iter().flatten()
    }
    let blocks = parts(&body["messages"])
        .flat_map(|message| parts(&message["content"]))
        .flat_map(|block| {
            std::iter::once(block).chain(
                (block["type"] == "tool_result")
                    .then(|| parts(&block["content"]))
                    .into_iter()
                    .flatten(),
            )
        });
    for block in blocks {
        match block["type"].as_str() {
            Some("image")
                if !matches!(block["source"]["type"].as_str(), Some("base64" | "url")) =>
            {
                return Err(invalid());
            }
            Some("document" | "audio" | "video") => return Err(invalid()),
            _ => {}
        }
    }
    Ok(())
}

pub(crate) async fn read(response: rquest::Response) -> Result<Value, GatewayError> {
    let bytes = crate::protocol::upstream_body::collect_bounded_upstream_body(
        response,
        "AMD Radeon Messages",
    )
    .await
    .map_err(|_| response_error())?;
    let body = crate::protocol::unique_json::parse(&bytes).map_err(|_| response_error())?;
    anthropic::native_admission::validate(&body).map_err(|_| response_error())?;
    Ok(body)
}

pub(crate) fn stream_error() -> crate::protocol::stream_error::ProtocolStreamError {
    crate::protocol::stream_error::ProtocolStreamError::classified(
        "invalid_amd_radeon_stream: incomplete or invalid Messages stream",
        response_error(),
    )
}
