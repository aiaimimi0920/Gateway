//! Cline language requests use Chat, even when the inbound client speaks Responses.
use crate::protocol::{
    canonical::{CanonicalRelayRequest, EndpointKind, MessageRole},
    openai,
};
use crate::routing::candidate::ProviderAccountPayload;
use serde_json::{json, Value};

pub(super) fn selected(
    payload: &ProviderAccountPayload,
    path: &str,
    endpoint: EndpointKind,
) -> bool {
    matches!(
        endpoint,
        EndpointKind::Responses | EndpointKind::ChatCompletions
    ) && payload.canonical_adapter() == "openai_compatible"
        && payload.base_url.trim_end_matches('/') == "https://api.cline.bot/api/v1"
        && path == "/chat/completions"
}

pub(super) fn pack(req: &CanonicalRelayRequest, model: &str, stream: bool) -> Value {
    let mut body = openai::pack_chat_with(req, model, stream, |req| {
        req.messages
            .iter()
            .map(|message| {
                let mut wire = openai::pack_openai_message(message);
                if message.role == MessageRole::Assistant
                    && message.content.is_empty()
                    && !message.tool_calls.is_empty()
                {
                    wire["content"] = Value::Null;
                }
                wire
            })
            .collect()
    });
    if req.endpoint_kind == EndpointKind::Responses {
        // Responses storage is local to that API, not a Cline Chat control.
        body.as_object_mut().unwrap().remove("store");
        if req.tool_choice.is_none() && !req.tools.is_empty() {
            body["tool_choice"] = json!("auto");
        }
        if let Some(effort) = req
            .reasoning
            .as_ref()
            .and_then(|r| r.get("effort"))
            .and_then(Value::as_str)
        {
            body["reasoning_effort"] = json!(effort);
        }
    } else {
        preserve_native_history(req, &mut body);
        if let Some(reasoning) = &req.reasoning {
            body["reasoning"] = reasoning.clone();
        }
    }
    // Match the Cline SDK transform, including vendor-prefixed IDs like "openai/gpt-5".
    static COMPLETION_LIMIT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(^|[^a-zA-Z0-9])([oO][134]|[gG][pP][tT]-?[5-9])($|[^a-zA-Z0-9])")
            .unwrap()
    });
    if COMPLETION_LIMIT.is_match(model) {
        let fields = body.as_object_mut().unwrap();
        if let Some(limit) = fields.remove("max_tokens") {
            fields.entry("max_completion_tokens").or_insert(limit);
        }
    }
    body
}

fn preserve_native_history(req: &CanonicalRelayRequest, body: &mut Value) {
    let Some(raw) = req.raw_body["messages"].as_array() else {
        return;
    };
    let needs_replay = raw.iter().any(|m| {
        m["content"].is_array()
            || m["role"] == "assistant"
                && (m.get("reasoning_details").is_some()
                    || m.get("reasoning_content").is_some()
                    || m.get("tool_calls").is_some())
    });
    if !needs_replay || raw.len() != req.messages.len() {
        return;
    }
    // Never attach opaque reasoning or original arguments to edited/reordered history.
    let Ok(original) = openai::normalize_chat_completions(json!({"messages":raw})) else {
        return;
    };
    if original.messages != req.messages {
        return;
    }
    let wire = body["messages"]
        .as_array_mut()
        .expect("Chat pack always supplies messages");
    for (src, dst) in raw.iter().zip(wire) {
        if src["content"].is_array() {
            dst["content"] = src["content"].clone();
        }
        if src["role"] != "assistant" {
            continue;
        }
        for key in ["reasoning_details", "reasoning_content"] {
            if let Some(v) = src.get(key).filter(|v| {
                if key == "reasoning_details" {
                    v.is_array()
                } else {
                    v.is_string()
                }
            }) {
                dst[key] = v.clone();
            }
        }
        if let (Some(old), Some(new)) = (
            src["tool_calls"].as_array(),
            dst.get_mut("tool_calls").and_then(Value::as_array_mut),
        ) {
            for (a, b) in old.iter().zip(new) {
                if let Some(text) = a.pointer("/function/arguments").and_then(Value::as_str) {
                    b["function"]["arguments"] = json!(text);
                }
            }
        }
    }
}
