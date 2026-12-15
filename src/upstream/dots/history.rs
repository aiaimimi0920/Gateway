//! Cached history contains exact canonical message fingerprints, never image bytes or prompts.
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalMessage, CanonicalRelayResponse, ContentPart, MessageRole},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(super) type History = Vec<[u8; 32]>;
pub(super) const MAX_MESSAGES: usize = 512;

pub(super) fn fingerprint(values: &[Value]) -> Result<History, GatewayError> {
    if values.len() > MAX_MESSAGES {
        return Err(super::invalid(
            "dots_history_limit",
            "Dots 会话历史数量超限。",
        ));
    }
    values.iter().map(digest).collect()
}

fn digest(value: &Value) -> Result<[u8; 32], GatewayError> {
    let mut value = value.clone();
    // Both supported public protocols normalize function calls differently. The
    // raw field only repeats wire metadata; identity and arguments remain exact.
    if let Some(calls) = value.get_mut("tool_calls").and_then(Value::as_array_mut) {
        for call in calls {
            if matches!(
                call.get("type").and_then(Value::as_str),
                Some("function" | "function_call" | "custom_tool_call")
            ) {
                if call["type"] != "custom_tool_call" {
                    call["type"] = Value::String("function".into());
                }
                let namespace = call.pointer("/raw/namespace").cloned();
                if let Some(object) = call.as_object_mut() {
                    object.remove("raw");
                    if let Some(namespace) = namespace {
                        object.insert("namespace".into(), namespace);
                    }
                }
            }
        }
    }
    Ok(Sha256::digest(
        serde_json::to_vec(&value)
            .map_err(|_| super::invalid("dots_history_invalid", "Dots 会话历史无法序列化。"))?,
    )
    .into())
}

pub(super) fn reasoning_pin(
    request: &crate::protocol::canonical::CanonicalRelayRequest,
) -> Result<Option<[u8; 32]>, GatewayError> {
    let mut latest = None;
    let mut before_agent_fork = false;
    for item in request.raw_body["input"]
        .as_array()
        .into_iter()
        .flatten()
        .rev()
    {
        if item["type"] == "agent_message" {
            before_agent_fork = true;
            continue;
        }
        if !crate::protocol::dots::reasoning::claims_receipt(item) {
            continue;
        }
        if !crate::protocol::dots::reasoning::is_receipt(item) {
            return Err(super::invalid(
                "dots_unsupported_request",
                "Invalid or oversized Dots reasoning replay.",
            ));
        }
        if !before_agent_fork {
            latest.get_or_insert(item);
        }
    }
    latest
        .map(|receipt| digest(&crate::protocol::dots::reasoning::marker(receipt)))
        .transpose()
}

pub(super) fn response(history: &mut History, response: &Value) -> Result<bool, GatewayError> {
    let output = response["output"]
        .as_array()
        .expect("verified Responses output");
    let count = output
        .iter()
        .filter(|item| item["type"] != "web_search_call")
        .count();
    if history.len() + count > MAX_MESSAGES {
        return Ok(false);
    }
    let mut records = Vec::with_capacity(count);
    for item in output {
        if item["type"] == "reasoning" {
            // This is trusted Projection output, not external input. Large valid
            // summaries must not fail completion due to the smaller replay budget.
            records.push(crate::protocol::dots::reasoning::marker(item));
        } else {
            let request = crate::protocol::responses::normalize_responses(json!({
                "model": response["model"], "input": [item]
            }))?;
            records.extend(request.messages.iter().map(|message| json!(message)));
        }
    }
    append(history, &records)?;
    Ok(true)
}

pub(super) fn append(history: &mut History, tail: &[Value]) -> Result<(), GatewayError> {
    let tail = fingerprint(tail)?;
    if history.len() + tail.len() > MAX_MESSAGES {
        return Err(super::invalid(
            "dots_history_limit",
            "Dots 会话历史数量超限。",
        ));
    }
    history.extend(tail);
    Ok(())
}

pub(super) fn assistant(
    history: &mut History,
    answer: &CanonicalRelayResponse,
    desktop_bridge: bool,
) -> Result<(), GatewayError> {
    let mut message = CanonicalMessage {
        role: MessageRole::Assistant,
        content: if answer.text.is_empty() {
            Vec::new()
        } else {
            vec![ContentPart::Text {
                text: answer.text.clone(),
            }]
        },
        name: None,
        tool_call_id: None,
        tool_calls: answer.tool_calls.clone(),
    };
    if !desktop_bridge {
        return append(history, &[json!(message)]);
    }
    // The bridge projects text before its held calls. Codex replays each
    // Responses output item as a separate canonical message in that order.
    let mut items = Vec::new();
    let calls = std::mem::take(&mut message.tool_calls);
    if !message.content.is_empty() {
        items.push(json!(message));
    }
    for call in calls {
        items.push(json!(CanonicalMessage {
            role: MessageRole::Assistant,
            content: Vec::new(),
            name: None,
            tool_call_id: None,
            tool_calls: vec![call],
        }));
    }
    append(history, &items)
}
