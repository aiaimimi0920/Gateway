//! Validate the original boundary before lossy canonical normalization can hide unsupported data.
use super::unsupported;
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayRequest, EndpointKind},
};
use serde_json::Value;

pub(super) fn validate(req: &CanonicalRelayRequest) -> Result<(), GatewayError> {
    let body = &req.raw_body;
    if !body.is_object()
        || body.get("model").is_some_and(|v| !v.is_string())
        || body.get("stream").is_some_and(|v| !v.is_boolean())
        || body.get("user").is_some_and(|v| !v.is_string())
        || body.get("metadata").is_some_and(|v| !v.is_object())
        || body.get("tools").is_some_and(|v| !v.is_array())
    {
        return Err(unsupported());
    }
    let valid = match req.endpoint_kind {
        EndpointKind::ChatCompletions => body["messages"]
            .as_array()
            .is_some_and(|messages| messages.iter().all(chat_message)),
        EndpointKind::Responses => {
            body.get("instructions").is_none_or(Value::is_string)
                && (body["input"].is_string()
                    || body["input"]
                        .as_array()
                        .is_some_and(|items| items.iter().all(response_item)))
        }
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(unsupported())
    }
}

fn keys(value: &Value, allowed: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.keys().all(|key| allowed.contains(&key.as_str())))
}

fn content(value: &Value, kinds: &[&str], nullable: bool, image_kind: Option<&str>) -> bool {
    value.is_string()
        || (nullable && value.is_null())
        || value.as_array().is_some_and(|parts| {
            !parts.is_empty()
                && parts.iter().all(|part| {
                    (keys(part, &["type", "text", "annotations"])
                        && part["type"]
                            .as_str()
                            .is_some_and(|kind| kinds.contains(&kind))
                        && part["text"].is_string()
                        && part.get("annotations").is_none_or(|v| {
                            part["type"] == "output_text" && v.as_array().is_some_and(Vec::is_empty)
                        }))
                        || (image_kind.is_some_and(|kind| part["type"] == kind) && image(part))
                })
        })
}

fn image(part: &Value) -> bool {
    match part["type"].as_str() {
        Some("image_url") => {
            keys(part, &["type", "image_url"])
                && keys(&part["image_url"], &["url", "detail"])
                && part["image_url"]["url"].is_string()
                && part["image_url"].get("detail").is_none_or(|v| v == "auto")
        }
        Some("input_image") => {
            keys(part, &["type", "image_url", "detail"])
                && part["image_url"].is_string()
                && part.get("detail").is_none_or(|v| v == "auto")
        }
        _ => false,
    }
}

fn chat_message(message: &Value) -> bool {
    if !keys(message, &["role", "content", "tool_calls", "tool_call_id"])
        || !content(
            &message["content"],
            &["text"],
            message["role"] == "assistant",
            matches!(message["role"].as_str(), Some("user" | "tool")).then_some("image_url"),
        )
    {
        return false;
    }
    match message["role"].as_str() {
        Some("assistant") => {
            message.get("tool_call_id").is_none()
                && message.get("tool_calls").is_none_or(|calls| {
                    calls.as_array().is_some_and(|calls| {
                        calls.iter().all(|call| {
                            keys(call, &["id", "type", "function"])
                                && call["id"].is_string()
                                && call["type"] == "function"
                                && keys(&call["function"], &["name", "arguments"])
                                && call["function"]["name"].is_string()
                                && call["function"]["arguments"].is_string()
                        })
                    })
                })
        }
        Some("tool") => message["tool_call_id"].is_string() && message.get("tool_calls").is_none(),
        Some("system" | "developer" | "user") => {
            message.get("tool_calls").is_none() && message.get("tool_call_id").is_none()
        }
        _ => false,
    }
}

fn response_item(item: &Value) -> bool {
    if item.get("status").is_some_and(|v| v != "completed")
        || item.get("type").is_some_and(|v| !v.is_string())
        || item.get("id").is_some_and(|v| !v.is_string())
    {
        return false;
    }
    match item["type"].as_str() {
        Some("function_call_output") => {
            keys(item, &["type", "call_id", "output", "status", "id"])
                && item["call_id"].is_string()
                && content(
                    &item["output"],
                    &["input_text", "output_text", "text"],
                    false,
                    Some("input_image"),
                )
        }
        Some("function_call") => {
            keys(
                item,
                &["type", "call_id", "name", "arguments", "status", "id"],
            ) && item["call_id"].is_string()
                && item["name"].is_string()
                && item["arguments"].is_string()
        }
        None | Some("message") => {
            keys(item, &["type", "role", "content", "status", "id"])
                && matches!(
                    item["role"].as_str(),
                    Some("system" | "developer" | "user" | "assistant")
                )
                && content(
                    &item["content"],
                    &["input_text", "output_text", "text"],
                    false,
                    (item["role"] == "user").then_some("input_image"),
                )
        }
        // Reasoning/custom/shell records must not disappear or masquerade as function results.
        _ => false,
    }
}
