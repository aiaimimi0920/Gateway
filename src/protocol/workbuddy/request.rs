use super::{validate, Region};
use crate::{
    error::GatewayError,
    protocol::{
        canonical::{CanonicalRelayRequest, EndpointKind, MessageRole},
        openai,
    },
    routing::candidate::ProviderAccountPayload,
    upstream::common::RequestPlan,
};
use serde_json::{json, Value};
use std::collections::HashSet;

fn unsupported() -> GatewayError {
    GatewayError::bad_request("WorkBuddy supports stateless text and paired function calls only; check tools and generation options.")
        .with_code("unsupported_workbuddy_request")
}

fn paired(req: &CanonicalRelayRequest) -> Result<(), GatewayError> {
    let mut pending = HashSet::new();
    for msg in &req.messages {
        if msg.role == MessageRole::Tool {
            if !pending.remove(msg.tool_call_id.as_deref().ok_or_else(unsupported)?) {
                return Err(unsupported());
            }
        } else if !pending.is_empty() {
            return Err(unsupported());
        }
        for call in &msg.tool_calls {
            let id = call
                .id
                .as_deref()
                .filter(|id| !id.is_empty())
                .ok_or_else(unsupported)?;
            if msg.role != MessageRole::Assistant || !pending.insert(id) {
                return Err(unsupported());
            }
        }
    }
    if !pending.is_empty() {
        return Err(unsupported());
    }
    Ok(())
}

pub(crate) fn plan(
    region: Region,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<RequestPlan, GatewayError> {
    validate(Some(region.id()), payload)?;
    if payload.api_key.is_empty() {
        return Err(super::invalid());
    }
    openai::text_tools_request::validate(req, unsupported)?;
    paired(req)?;
    if req.messages.is_empty()
        || model.is_empty()
        || model.len() > 256
        || model.chars().any(char::is_control)
        || model.starts_with("cn:")
        || model.starts_with("global:")
        || req
            .raw_body
            .get("response_format")
            .is_some_and(|v| !v.is_null())
        || req
            .raw_body
            .pointer("/text/format")
            .is_some_and(|v| v["type"] != "text")
    {
        return Err(unsupported());
    }

    // Use canonical (post-policy) history. Avoid name-based o-series rewrites.
    let mut body = openai::pack_chat_with(req, "", true, |r| {
        r.messages.iter().map(openai::pack_openai_message).collect()
    });
    let obj = body.as_object_mut().expect("Chat packer returns an object");
    for local in ["store", "background", "metadata", "user", "n", "modalities"] {
        obj.remove(local);
    }
    if let Some(cap) = obj.remove("max_completion_tokens") {
        if obj.get("max_tokens").is_some_and(|v| *v != cap) {
            return Err(unsupported());
        }
        obj.insert("max_tokens".into(), cap);
    }
    if obj
        .get("max_tokens")
        .is_some_and(|v| v.as_u64().is_none_or(|n| n == 0))
        || obj.keys().any(|k| {
            !matches!(
                k.as_str(),
                "model"
                    | "stream"
                    | "stream_options"
                    | "messages"
                    | "tools"
                    | "tool_choice"
                    | "max_tokens"
                    | "temperature"
                    | "top_p"
                    | "stop"
                    | "parallel_tool_calls"
            )
        })
        || obj["stream_options"].as_object().is_none_or(|m| {
            m.keys().any(|k| k != "include_usage") || !m["include_usage"].is_boolean()
        })
    {
        return Err(unsupported());
    }
    if let Some(choice) = obj.remove("tool_choice") {
        if choice == "none" {
            obj.remove("tools");
        } else if choice == "auto" || choice == "required" {
            obj.insert("tool_choice".into(), choice);
        } else {
            let name = choice
                .pointer("/function/name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(unsupported)?;
            if choice["type"] != "function"
                || !req.tools.iter().any(|t| t.name.as_deref() == Some(name))
            {
                return Err(unsupported());
            }
            obj.insert("tool_choice".into(), json!(name));
        }
    }
    if region == Region::Global && req.messages[0].role != MessageRole::System {
        obj.get_mut("messages")
            .and_then(Value::as_array_mut)
            .ok_or_else(unsupported)?
            .insert(
                0,
                json!({"role":"system","content":"You are a helpful assistant."}),
            );
    }
    body["model"] = json!(model);
    body["stream"] = json!(true);
    Ok(RequestPlan {
        url: format!("{}/chat/completions", region.base()),
        method: rquest::Method::POST,
        query: vec![],
        body: Some(body),
        response_kind: EndpointKind::ChatCompletions,
    })
}
