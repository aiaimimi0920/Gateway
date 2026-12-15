//! Public summary receipts are replay proofs, not imported reasoning or new model input.
use super::{namespace::only_keys, unsupported_detail};
use crate::{error::GatewayError, protocol::canonical::CanonicalRelayRequest};
use serde_json::{json, Value};

const MAX_RECEIPTS: usize = 256;
const MAX_BYTES: usize = 1024 * 1024;

/// Routing ownership hint only; malformed receipts must not escape to another adapter.
pub(crate) fn claims_receipt(item: &Value) -> bool {
    item["type"] == "reasoning"
        && item["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("rs_resp_dots_"))
}

pub(crate) fn is_receipt(item: &Value) -> bool {
    claims_receipt(item)
        && only_keys(item, &["type", "id", "status", "summary"])
        && item["id"].as_str().is_some_and(|id| id.len() <= 128)
        && item
            .get("status")
            .is_none_or(|status| status == "completed")
        && item["summary"].as_array().is_some_and(|parts| {
            parts.len() <= MAX_RECEIPTS
                && parts.iter().all(|part| {
                    only_keys(part, &["type", "text"])
                        && part["type"] == "summary_text"
                        && part["text"]
                            .as_str()
                            .is_some_and(|text| text.len() <= MAX_BYTES)
                })
        })
}

pub(crate) fn marker(item: &Value) -> Value {
    let mut item = item.clone();
    item["status"] = json!("completed");
    json!({"dots_reasoning_receipt": item})
}

/// Insert receipts at their exact canonical positions, including between tool calls.
/// The caller must later match the complete history against an owned live session.
pub(crate) fn insert_history(
    request: &CanonicalRelayRequest,
    history: &mut Vec<Value>,
) -> Result<bool, GatewayError> {
    let Some(input) = request.raw_body["input"].as_array() else {
        return Ok(false);
    };
    if !input.iter().any(|item| item["type"] == "reasoning") {
        return Ok(false);
    }
    let invalid = || unsupported_detail("Invalid or oversized Dots reasoning replay.");
    // Preparation removes only leading system/developer instructions from history.
    let omitted = request
        .messages
        .len()
        .checked_sub(history.len())
        .ok_or_else(invalid)?;
    let last_agent_fork = input
        .iter()
        .rposition(|item| item["type"] == "agent_message");
    let mut message_index = usize::from(
        request.raw_body["instructions"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
    );
    let mut receipts = Vec::new();
    let mut seen_receipts = 0usize;
    let mut bytes = 0;
    for (item_index, item) in input.iter().enumerate() {
        match item["type"].as_str() {
            Some("reasoning") => {
                if !is_receipt(item) || seen_receipts == MAX_RECEIPTS {
                    return Err(invalid());
                }
                seen_receipts += 1;
                bytes += item["summary"]
                    .as_array()
                    .expect("validated summary")
                    .iter()
                    .map(|part| part["text"].as_str().expect("validated text").len())
                    .sum::<usize>();
                if bytes > MAX_BYTES {
                    return Err(invalid());
                }
                if last_agent_fork.is_some_and(|fork_index| item_index < fork_index) {
                    continue;
                }
                let position = message_index.checked_sub(omitted).ok_or_else(invalid)?;
                receipts.push((position, marker(item)));
            }
            Some("additional_tools" | "web_search_call") => {}
            _ => message_index += 1,
        }
    }
    if message_index != request.messages.len() {
        return Err(invalid());
    }
    if receipts.is_empty() {
        return Ok(false);
    }
    for (offset, (position, receipt)) in receipts.into_iter().enumerate() {
        if position + offset > history.len() {
            return Err(invalid());
        }
        history.insert(position + offset, receipt);
    }
    Ok(true)
}
