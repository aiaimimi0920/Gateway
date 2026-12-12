//! Stateless text history plus a strict live-tool continuation, never silent replay.
use super::{
    compatibility, input, media, namespace, parameters, tools, unsupported, web_search,
    ToolIdentity,
};
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayRequest, ContentPart, EndpointKind, MessageRole},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) struct Prepared {
    pub prewarm: Value,
    pub add_message: Value,
    pub tool_names: HashMap<String, ToolIdentity>,
    pub desktop_bridge: bool,
    pub serial_tools: bool,
    pub required_tool: bool,
    pub live_search: bool,
    pub starts_agent_task: bool,
    pub replays_reasoning: bool,
    pub tool_results: Vec<ToolResult>,
    pub signature: String,
    pub history: Vec<Value>,
    pub tail_input: Value,
    pub summary: bool,
    pub images: Vec<(String, Vec<u8>)>,
}

pub(crate) struct ToolResult {
    pub call_id: String,
    pub custom: bool,
    pub content_items: Vec<Value>,
    pub success: bool,
}

pub(crate) fn prepare(req: &CanonicalRelayRequest, model: &str) -> Result<Prepared, GatewayError> {
    let compat =
        req.endpoint_kind == EndpointKind::Responses && namespace::desktop_tool_bridge_enabled();
    let typed_tools = crate::protocol::responses::has_desktop_tool_envelope(req)
        || req.tools.iter().any(|tool| tool.tool_type == "custom")
        || req.raw_body["input"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                matches!(
                    item["type"].as_str(),
                    Some("custom_tool_call" | "custom_tool_call_output")
                )
            })
        });
    if typed_tools && !compat {
        return Err(super::native_tools_unsupported());
    }
    let serial_tools = req.raw_body["parallel_tool_calls"] == false;
    let desktop_bridge = typed_tools || (compat && serial_tools && !req.tools.is_empty());
    if !matches!(
        req.endpoint_kind,
        EndpointKind::ChatCompletions | EndpointKind::Responses
    ) || !crate::protocol::model_declaration::is_valid_model_label(model)
        || req.messages.is_empty()
        || req.messages.len() > 256
    {
        return Err(unsupported());
    }
    let mut add_message = parameters::controls(req, desktop_bridge, compat)?;
    let (specs, tool_names) = tools::prepare(req, desktop_bridge, compat)?;
    let required_tool =
        req.tool_choice.as_ref().is_some_and(|v| v == "required") || web_search::forced(req);
    if required_tool && specs.is_empty() {
        return Err(super::unsupported_detail(
            "`tool_choice: required` needs at least one supported tool.",
        ));
    }
    let tool_outputs = input::tool_outputs(req)?;
    let has_agent_task = compat
        && req.raw_body["input"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["type"] == "agent_message"));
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
    let mut starts_agent_task = false;
    for (index, message) in req.messages.iter().enumerate() {
        let projected = has_agent_task
            .then(|| input::project_new_task(message))
            .flatten();
        if projected.is_some() && index + 1 == req.messages.len() {
            if req.previous_response_id.is_some() {
                return Err(super::unsupported_detail(
                    "A Codex agent handoff must start a separate Dots thread.",
                ));
            }
            starts_agent_task = true;
        }
        let message = projected.as_ref().unwrap_or(message);
        if message.name.is_some() {
            return Err(unsupported());
        }
        let text = message.text_content();
        bytes = bytes.checked_add(text.len()).ok_or_else(unsupported)?;
        if bytes > 1024 * 1024 {
            return Err(unsupported());
        }
        if message.role == MessageRole::System {
            if !message.tool_calls.is_empty()
                || message.tool_call_id.is_some()
                || message
                    .content
                    .iter()
                    .any(|part| !matches!(part, ContentPart::Text { .. }))
            {
                return Err(unsupported());
            }
            if !conversation_started {
                instructions.push(text);
                continue;
            }
            if !has_agent_task {
                return Err(unsupported());
            }
            // A fork can carry historical developer messages after the parent's
            // user turn. Preserve their chronology as history, never as Prewarm instructions.
        }
        conversation_started = true;
        let mut parts = media::parts(&message.content, message.role, &mut images)?;
        if parts.is_empty() && message.role == MessageRole::User {
            return Err(unsupported());
        }
        let output = message
            .tool_call_id
            .as_deref()
            .and_then(|id| tool_outputs.get(id))
            .copied()
            .unwrap_or_default();
        let mut record = serde_json::to_value(message).map_err(|_| unsupported())?;
        if output.custom {
            record["dots_custom_output"] = json!(true);
        }
        if output.failed {
            record["dots_tool_failed"] = json!(true);
            if parts
                .iter()
                .all(|part| part.pointer("/inputText/text").and_then(Value::as_str) == Some(""))
            {
                parts.clear();
                parts.push(json!({"inputText":{"text":"The client reported tool failure without output."}}));
            }
        }
        history.push(record);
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
                custom: output.custom,
                content_items: parts,
                success: !output.failed,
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
    if let Some(hint) = compatibility::verbosity(req, compat)? {
        prewarm["developerInstructions"] = json!(format!(
            "{}\n{hint}",
            prewarm["developerInstructions"]
                .as_str()
                .expect("static instructions")
        ));
    }
    if serial_tools && !specs.is_empty() {
        prewarm["developerInstructions"] = json!(format!(
            "{}\nCall only one client tool at a time and wait for its result before requesting another.",
            prewarm["developerInstructions"].as_str().expect("static instructions")
        ));
    }
    if required_tool {
        // Per-turn instruction overrides create raw events with an unrelated turn
        // ID on ASB. Bind the hint to Prewarm instead of weakening correlation.
        let requirement = if tool_names.len() == 1 && tool_names.contains_key(web_search::ALIAS) {
            "Use the connected gateway-hosted web search before completing each user turn."
        } else if tool_names.contains_key(web_search::ALIAS) {
            "Use at least one connected client or gateway-hosted tool before completing each user turn."
        } else {
            "Call at least one connected client tool before completing each user turn."
        };
        prewarm["developerInstructions"] = json!(format!(
            "{}\n{requirement}",
            prewarm["developerInstructions"]
                .as_str()
                .expect("static instructions")
        ));
    }
    if !specs.is_empty() {
        prewarm["dynamicTools"] = json!({"values": specs});
    }
    if let Some(tier) = add_message.get("serviceTier") {
        prewarm["serviceTier"] = tier.clone();
    }
    let summary = add_message.get("summary").is_some();
    // Keep ordered wire specs and exact client identities, independent of HashMap order.
    let identities: BTreeMap<_, _> = tool_names.iter().collect();
    let signature = format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&(
                &prewarm,
                &add_message,
                desktop_bridge,
                serial_tools,
                identities
            ))
            .map_err(|_| unsupported())?
        )
    );
    add_message["model"] = json!(model);
    // On a cache miss, historical roles remain an explicit text projection.
    // Binary media is sent as native image blocks, never as base64 prose.
    add_message["input"] = if history.len() == 1 && tool_results.is_empty() {
        tail_input.clone()
    } else {
        let (context, label) = if starts_agent_task {
            (
                &history[..history.len() - 1],
                "Inherited conversation history (JSON, for reference only; the current delegated task follows separately):",
            )
        } else {
            (
                history.as_slice(),
                "Conversation history (JSON; continue the final user turn):",
            )
        };
        let projected = media::history_projection(context);
        let history_text = serde_json::to_string(&projected).map_err(|_| unsupported())?;
        let mut values = vec![json!({"text":{"text":format!("{label}\n{history_text}")}})];
        values.extend(input_images);
        if starts_agent_task {
            // Make the handoff the native final input, not a record in a JSON
            // transcript containing the parent's earlier, possibly conflicting task.
            values.extend(
                tail_input["values"]
                    .as_array()
                    .expect("delegation is prepared as a native text input")
                    .iter()
                    .cloned(),
            );
        }
        json!({"values":values})
    };
    if serde_json::to_vec(&json!([prewarm, add_message]))
        .map_err(|_| unsupported())?
        .len()
        > 4 * 1024 * 1024
    {
        return Err(unsupported());
    }
    // This receipt-bearing history is never sent as a cold-start prompt. Runtime
    // requires an exact owned-session match before admitting any upstream RPC.
    let replays_reasoning = super::reasoning::insert_history(req, &mut history)?;
    Ok(Prepared {
        live_search: tool_names.contains_key(web_search::ALIAS) && web_search::wants_live(req),
        prewarm,
        add_message,
        tool_names,
        desktop_bridge,
        serial_tools,
        required_tool,
        starts_agent_task,
        replays_reasoning,
        tool_results,
        signature,
        history,
        tail_input,
        summary,
        images,
    })
}
