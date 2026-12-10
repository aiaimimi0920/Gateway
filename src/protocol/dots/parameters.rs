//! Only controls with an observed ASB wire mapping are admitted.
use super::{compatibility, unsupported_detail};
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayRequest, EndpointKind},
};
use serde_json::{json, Value};

pub(super) fn controls(
    req: &CanonicalRelayRequest,
    bridge: bool,
    compat: bool,
) -> Result<Value, GatewayError> {
    super::input::validate(req, bridge, compat)?;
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
                    "messages" | "reasoning_effort" | "stream_options" | "response_format" | "n"
                )
            }
            EndpointKind::Responses => matches!(
                key,
                "input"
                    | "instructions"
                    | "reasoning"
                    | "text"
                    | "previous_response_id"
                    | "include"
                    | "prompt_cache_key"
                    | "client_metadata"
            ),
            _ => false,
        }
    };
    if req.endpoint_kind == EndpointKind::Responses {
        compatibility::telemetry(req, compat)?;
    }
    if req
        .raw_body
        .as_object()
        .is_some_and(|body| body.keys().any(|k| !allowed(k)))
        || req
            .extra
            .keys()
            .any(|k| !allowed(k) && k != "gateway_auto_cache")
    {
        return Err(unsupported_detail(
            "An unsupported top-level field is present.",
        ));
    }
    if req
        .previous_response_id
        .as_ref()
        .is_some_and(|id| !valid_response_id(id))
        || req
            .raw_body
            .get("previous_response_id")
            .is_some_and(|v| !v.as_str().is_some_and(valid_response_id))
    {
        return Err(unsupported_detail(
            "`previous_response_id` must be a Dots response ID.",
        ));
    }
    if req.raw_body.get("store").is_some_and(|v| v != false) {
        return Err(unsupported_detail("`store` must be false."));
    }
    if req
        .raw_body
        .get("n")
        .or_else(|| req.extra.get("n"))
        .is_some_and(|v| v.as_u64() != Some(1))
    {
        return Err(unsupported_detail(
            "Dots can return only one choice (`n: 1`).",
        ));
    }
    if req.raw_body.get("parallel_tool_calls").is_some_and(|v| {
        v != true && !(v == false && (compat || req.endpoint_kind == EndpointKind::ChatCompletions))
    }) {
        return Err(unsupported_detail(
            "Invalid or unsupported `parallel_tool_calls` value.",
        ));
    }
    if req.tool_choice.as_ref().is_some_and(|v| {
        v != "auto" && v != "none" && v != "required" && !(compat && super::web_search::forced(req))
    }) {
        return Err(unsupported_detail(
            "`tool_choice` must be auto, none or required.",
        ));
    }
    if let Some(options) = req.raw_body.get("stream_options") {
        let Some(options) = options.as_object() else {
            return Err(unsupported_detail("Invalid `stream_options`."));
        };
        if !req.stream
            || options
                .iter()
                .any(|(k, v)| k != "include_usage" || !v.is_boolean())
        {
            return Err(unsupported_detail("Invalid `stream_options`."));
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
                .iter()
                .any(|(k, v)| match k.as_str() {
                    "effort" | "summary" => false,
                    "context" => !compat || v != "all_turns",
                    _ => true,
                })
    }) {
        return Err(unsupported_detail("Invalid `reasoning` configuration."));
    }
    if let Some(summary) = reasoning.and_then(|v| v.get("summary")) {
        match summary.as_str() {
            Some("auto") => body["summary"] = json!({"string":"REASONING_SUMMARY_STRING_AUTO"}),
            Some("none") => {}
            _ => return Err(unsupported_detail("Unsupported `reasoning.summary`.")),
        }
    }
    if let Some(schema) = super::structured::schema(req, compat)? {
        body["outputSchema"] = schema;
    }
    let effort = reasoning
        .and_then(|v| v.get("effort"))
        .or_else(|| req.raw_body.get("reasoning_effort"));
    if let Some(effort) = effort {
        let Some(effort) = effort.as_str() else {
            return Err(unsupported_detail("Invalid reasoning effort."));
        };
        if !matches!(
            effort,
            "low" | "medium" | "high" | "xhigh" | "max" | "ultra"
        ) {
            return Err(unsupported_detail("Unsupported reasoning effort."));
        }
        if req
            .raw_body
            .get("reasoning_effort")
            .is_some_and(|v| v != effort)
        {
            return Err(unsupported_detail("Conflicting reasoning effort."));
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
            return Err(unsupported_detail("Invalid `service_tier`."));
        };
        if !matches!(tier, "default" | "fast" | "flex" | "ultrafast") {
            return Err(unsupported_detail("Unsupported `service_tier`."));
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
