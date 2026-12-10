//! Only controls with an observed ASB wire mapping are admitted.
use super::unsupported;
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayRequest, EndpointKind},
};
use serde_json::{json, Value};

pub(super) fn controls(req: &CanonicalRelayRequest) -> Result<Value, GatewayError> {
    super::input::validate(req)?;
    let allowed = |key: &str| {
        matches!(
            key,
            "model"
                | "stream"
                | "tools"
                | "tool_choice"
                | "service_tier"
                | "metadata"
                | "user"
                | "store"
                | "parallel_tool_calls"
        ) || match req.endpoint_kind {
            EndpointKind::ChatCompletions => {
                matches!(
                    key,
                    "messages" | "reasoning_effort" | "stream_options" | "response_format"
                )
            }
            EndpointKind::Responses => matches!(
                key,
                "input" | "instructions" | "reasoning" | "text" | "previous_response_id"
            ),
            _ => false,
        }
    };
    if req
        .raw_body
        .as_object()
        .is_some_and(|body| body.keys().any(|k| !allowed(k)))
        || req
            .extra
            .keys()
            .any(|k| !allowed(k) && k != "gateway_auto_cache")
        || req
            .previous_response_id
            .as_ref()
            .is_some_and(|id| !valid_response_id(id))
        || req
            .raw_body
            .get("previous_response_id")
            .is_some_and(|v| !v.as_str().is_some_and(valid_response_id))
        || req.raw_body.get("store").is_some_and(|v| v != false)
        || req
            .raw_body
            .get("parallel_tool_calls")
            .is_some_and(|v| v != true)
        || req
            .tool_choice
            .as_ref()
            .is_some_and(|v| v != "auto" && v != "none")
    {
        return Err(unsupported());
    }
    if let Some(options) = req.raw_body.get("stream_options") {
        let Some(options) = options.as_object() else {
            return Err(unsupported());
        };
        if !req.stream
            || options
                .iter()
                .any(|(k, v)| k != "include_usage" || !v.is_boolean())
        {
            return Err(unsupported());
        }
    }
    let mut body = json!({});
    let reasoning = req
        .reasoning
        .as_ref()
        .or_else(|| req.raw_body.get("reasoning"));
    if reasoning.is_some_and(|v| {
        !v.is_object()
            || v.as_object()
                .unwrap()
                .keys()
                .any(|k| !matches!(k.as_str(), "effort" | "summary"))
    }) {
        return Err(unsupported());
    }
    if let Some(summary) = reasoning.and_then(|v| v.get("summary")) {
        match summary.as_str() {
            Some("auto") => body["summary"] = json!({"string":"REASONING_SUMMARY_STRING_AUTO"}),
            Some("none") => {}
            _ => return Err(unsupported()),
        }
    }
    if let Some(schema) = super::structured::schema(req)? {
        body["outputSchema"] = schema;
    }
    let effort = reasoning
        .and_then(|v| v.get("effort"))
        .or_else(|| req.raw_body.get("reasoning_effort"));
    if let Some(effort) = effort {
        let Some(effort) = effort.as_str() else {
            return Err(unsupported());
        };
        if !matches!(
            effort,
            "low" | "medium" | "high" | "xhigh" | "max" | "ultra"
        ) {
            return Err(unsupported());
        }
        if req
            .raw_body
            .get("reasoning_effort")
            .is_some_and(|v| v != effort)
        {
            return Err(unsupported());
        }
        // Never clamp a requested effort into another tier or invent an account default.
        body["effort"] = json!(effort);
    }
    if let Some(tier) = req
        .raw_body
        .get("service_tier")
        .or_else(|| req.extra.get("service_tier"))
    {
        let Some(tier) = tier.as_str() else {
            return Err(unsupported());
        };
        if !matches!(tier, "default" | "fast" | "flex" | "ultrafast") {
            return Err(unsupported());
        }
        if tier != "default" {
            body["serviceTier"] = json!({"string": tier});
        }
    }
    Ok(body)
}

fn valid_response_id(id: &str) -> bool {
    id.starts_with("resp_dots_")
        && id.len() > "resp_dots_".len()
        && id.len() <= 128
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
