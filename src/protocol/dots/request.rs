//! Stateless text history plus a strict live-tool continuation, never silent replay.
use super::{media, parameters, tools, unsupported};
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayRequest, ContentPart, EndpointKind, MessageRole},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub(crate) struct Prepared {
    pub prewarm: Value,
    pub add_message: Value,
    pub tool_names: HashMap<String, String>,
    pub tool_results: Vec<ToolResult>,
    pub signature: String,
    pub history: Vec<Value>,
    pub tail_input: Value,
    pub summary: bool,
    pub images: Vec<(String, Vec<u8>)>,
}

pub(crate) struct ToolResult {
    pub call_id: String,
    pub content_items: Vec<Value>,
    pub success: bool,
}

pub(crate) fn prepare(req: &CanonicalRelayRequest, model: &str) -> Result<Prepared, GatewayError> {
    if !matches!(
        req.endpoint_kind,
        EndpointKind::ChatCompletions | EndpointKind::Responses
    ) || !crate::protocol::model_declaration::is_valid_model_label(model)
        || req.messages.is_empty()
        || req.messages.len() > 256
    {
        return Err(unsupported());
    }
    let mut add_message = parameters::controls(req)?;
    let (specs, tool_names) = tools::prepare(req)?;
    let mut instructions = Vec::new();
    let mut history = Vec::new();
    let mut images = Vec::new();
    let mut input_images = Vec::new();
    let mut tail_input = json!({"values":[]});
    let tail = req
        .messages
        .iter()
        .rposition(|message| message.role != MessageRole::Tool)
        .map_or(0, |index| index + 1);
    let mut tool_results = Vec::new();
    let mut ids = HashSet::new();
    let mut bytes = 0usize;
    let mut conversation_started = false;
    for (index, message) in req.messages.iter().enumerate() {
        if message.name.is_some() {
            return Err(unsupported());
        }
        let text = message.text_content();
        bytes = bytes.checked_add(text.len()).ok_or_else(unsupported)?;
        if bytes > 1024 * 1024 {
            return Err(unsupported());
        }
        if message.role == MessageRole::System {
            if conversation_started
                || !message.tool_calls.is_empty()
                || message.tool_call_id.is_some()
                || message
                    .content
                    .iter()
                    .any(|part| !matches!(part, ContentPart::Text { .. }))
            {
                return Err(unsupported());
            }
            instructions.push(text);
            continue;
        }
        conversation_started = true;
        let parts = media::parts(&message.content, message.role, &mut images)?;
        if parts.is_empty() && matches!(message.role, MessageRole::User | MessageRole::Tool) {
            return Err(unsupported());
        }
        history.push(serde_json::to_value(message).map_err(|_| unsupported())?);
        if index >= tail {
            let id = message.tool_call_id.as_ref().ok_or_else(unsupported)?;
            if id.is_empty()
                || id.len() > 128
                || !ids.insert(id.clone())
                || !message.tool_calls.is_empty()
            {
                return Err(unsupported());
            }
            tool_results.push(ToolResult {
                call_id: id.clone(),
                content_items: parts,
                success: true,
            });
        } else {
            if message.role == MessageRole::User {
                tail_input = json!({"values":parts});
            }
            for part in &message.content {
                if let ContentPart::ImageUrl { image_url, .. } = part {
                    input_images.push(json!({"image":{"image":{"url":image_url}}}));
                }
            }
        }
    }
    if tool_results.is_empty()
        && (req
            .messages
            .last()
            .is_none_or(|m| m.role != MessageRole::User)
            || history.is_empty())
    {
        return Err(unsupported());
    }
    let mut prewarm = json!({
        "ephemeral": true, "threadSource": "aeon_child", "model": model,
        "deferredEnvironment": true, "enableTokenUsageProjection": true,
        "config": {"features": {"flags": {"apps": false}}},
        "developerInstructions": "Continue the supplied conversation. No cloud execution environment is provided. Use only the connected gateway_tool functions for client-side actions; their names are aliases for the client tools described in their schemas."
    });
    if !instructions.is_empty() {
        prewarm["baseInstructions"] = json!(instructions.join("\n\n"));
    }
    if !specs.is_empty() {
        prewarm["dynamicTools"] = json!({"values": specs});
    }
    if let Some(tier) = add_message.get("serviceTier") {
        prewarm["serviceTier"] = tier.clone();
    }
    let summary = add_message.get("summary").is_some();
    let signature = format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&json!([prewarm, add_message])).map_err(|_| unsupported())?
        )
    );
    add_message["model"] = json!(model);
    // On a cache miss, historical roles remain an explicit text projection.
    // Binary media is sent as native image blocks, never as base64 prose.
    let projected = media::history_projection(&history);
    let input = if history.len() == 1 && history[0]["role"] == "user" {
        req.messages
            .last()
            .expect("nonempty validated messages")
            .text_content()
    } else {
        format!(
            "Conversation history (JSON; continue the final user turn):\n{}",
            serde_json::to_string(&projected).map_err(|_| unsupported())?
        )
    };
    let mut values = vec![json!({"text":{"text":input}})];
    values.extend(input_images);
    add_message["input"] = if history.len() == 1 && tool_results.is_empty() {
        tail_input.clone()
    } else {
        json!({"values":values})
    };
    if serde_json::to_vec(&json!([prewarm, add_message]))
        .map_err(|_| unsupported())?
        .len()
        > 4 * 1024 * 1024
    {
        return Err(unsupported());
    }
    Ok(Prepared {
        prewarm,
        add_message,
        tool_names,
        tool_results,
        signature,
        history,
        tail_input,
        summary,
        images,
    })
}
