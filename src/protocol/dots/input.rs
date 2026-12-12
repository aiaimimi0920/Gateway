//! Validate the original boundary before lossy canonical normalization can hide unsupported data.
use super::{unsupported, unsupported_detail};
use crate::{
    error::GatewayError,
    protocol::{
        canonical::{
            CanonicalMessage, CanonicalRelayRequest, ContentPart, EndpointKind, MessageRole,
        },
        responses::is_codex_standalone_context,
    },
};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ToolOutput {
    pub custom: bool,
    pub failed: bool,
}

pub(super) fn tool_outputs(
    req: &CanonicalRelayRequest,
) -> Result<HashMap<&str, ToolOutput>, GatewayError> {
    let responses = req.endpoint_kind == EndpointKind::Responses;
    let mut outputs = HashMap::new();
    let items = &req.raw_body[if responses { "input" } else { "messages" }];
    for item in items.as_array().into_iter().flatten() {
        let (key, custom) = match item["type"].as_str() {
            Some("custom_tool_call_output") if responses => ("call_id", true),
            Some("function_call_output") if responses && !is_codex_standalone_context(item) => {
                ("call_id", false)
            }
            _ if !responses && item["role"] == "tool" => ("tool_call_id", false),
            _ => continue,
        };
        let id = item[key].as_str().ok_or_else(unsupported)?;
        let output = ToolOutput {
            custom,
            failed: failed_output(item, responses),
        };
        if outputs
            .insert(id, output)
            .is_some_and(|prior| prior != output)
        {
            return Err(unsupported_detail(
                "Conflicting tool result metadata for one call ID.",
            ));
        }
    }
    Ok(outputs)
}

fn failed_output(item: &Value, responses: bool) -> bool {
    item["is_error"] == true
        || (responses && matches!(item["status"].as_str(), Some("failed" | "incomplete")))
}

fn tool_content(value: &Value, kinds: &[&str], failed: bool, image_kind: &str) -> bool {
    (failed && value.is_null())
        || value.as_array().is_some_and(Vec::is_empty)
        || content(value, kinds, false, Some(image_kind))
}

pub(super) fn validate(
    req: &CanonicalRelayRequest,
    bridge: bool,
    compat: bool,
) -> Result<(), GatewayError> {
    let body = &req.raw_body;
    if !body.is_object()
        || body.get("model").is_some_and(|v| !v.is_string())
        || body.get("stream").is_some_and(|v| !v.is_boolean())
        || body.get("user").is_some_and(|v| !v.is_string())
        || body.get("metadata").is_some_and(|v| !v.is_object())
        || body.get("tools").is_some_and(|v| !v.is_array())
    {
        return Err(unsupported_detail("Invalid request envelope."));
    }
    match req.endpoint_kind {
        EndpointKind::ChatCompletions => body["messages"]
            .as_array()
            .filter(|messages| messages.iter().all(chat_message))
            .map(|_| ())
            .ok_or_else(|| unsupported_detail("Invalid or unsupported `messages` entry.")),
        EndpointKind::Responses => {
            if body.get("instructions").is_some_and(|v| !v.is_string()) {
                return Err(unsupported_detail("`instructions` must be a string."));
            }
            if body["input"].is_string() {
                return Ok(());
            }
            let items = body["input"]
                .as_array()
                .ok_or_else(|| unsupported_detail("`input` must be a string or an array."))?;
            if let Some(item) = items.iter().find(|item| {
                !(bridge && item["type"] == "additional_tools")
                    && !response_item(item, bridge, compat)
            }) {
                if item["type"] == "additional_tools" {
                    return Err(super::native_tools_unsupported());
                }
                return Err(unsupported_detail(match item["type"].as_str() {
                    Some("agent_message") => "Unsupported Codex agent message in `input`.",
                    Some("reasoning") => "Dots cannot replay reasoning entries in `input`.",
                    Some(
                        "custom_tool_call"
                        | "custom_tool_call_output"
                        | "local_shell_call"
                        | "local_shell_call_output",
                    ) => "Dots cannot replay custom or shell tool entries in `input`.",
                    None | Some("message") if item.get("phase").is_some() => {
                        "Dots cannot preserve the `input[].phase` message field."
                    }
                    _ => "Invalid or unsupported `input` entry.",
                }));
            }
            Ok(())
        }
        _ => Err(unsupported()),
    }
}

fn keys(value: &Value, allowed: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.keys().all(|key| allowed.contains(&key.as_str())))
}

fn content(value: &Value, kinds: &[&str], nullable: bool, image_kind: Option<&str>) -> bool {
    content_with_citations(value, kinds, nullable, image_kind, false)
}

fn content_with_citations(
    value: &Value,
    kinds: &[&str],
    nullable: bool,
    image_kind: Option<&str>,
    citations: bool,
) -> bool {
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
                            part["type"] == "output_text"
                                && (v.as_array().is_some_and(Vec::is_empty)
                                    || (citations
                                        && super::web_search::annotations(v, &part["text"])))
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
    if message["role"] == "tool" {
        return keys(message, &["role", "content", "tool_call_id", "is_error"])
            && message["tool_call_id"].is_string()
            && message.get("is_error").is_none_or(Value::is_boolean)
            && tool_content(
                &message["content"],
                &["text"],
                failed_output(message, false),
                "image_url",
            );
    }
    if !keys(message, &["role", "content", "tool_calls", "tool_call_id"])
        || !content(
            &message["content"],
            &["text"],
            message["role"] == "assistant",
            (message["role"] == "user").then_some("image_url"),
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
        Some("system" | "developer" | "user") => {
            message.get("tool_calls").is_none() && message.get("tool_call_id").is_none()
        }
        _ => false,
    }
}

fn response_item(item: &Value, bridge: bool, compat: bool) -> bool {
    if item["type"] == "reasoning" {
        return super::reasoning::is_receipt(item);
    }
    if item["type"] == "agent_message" {
        return compat && codex_new_task(item);
    }
    if is_codex_standalone_context(item) {
        return compat;
    }
    if item["type"] == "web_search_call" {
        return compat && super::web_search::history_item(item);
    }
    let output = matches!(
        item["type"].as_str(),
        Some("function_call_output" | "custom_tool_call_output")
    );
    if item.get("status").is_some_and(|v| {
        v != "completed" && !(output && matches!(v.as_str(), Some("failed" | "incomplete")))
    }) || item.get("type").is_some_and(|v| !v.is_string())
        || item.get("id").is_some_and(|v| !v.is_string())
    {
        return false;
    }
    match item["type"].as_str() {
        Some(kind @ ("function_call_output" | "custom_tool_call_output")) => {
            (kind == "function_call_output" || bridge)
                && keys(
                    item,
                    &["type", "call_id", "output", "status", "id", "is_error"],
                )
                && item["call_id"].is_string()
                && item.get("is_error").is_none_or(Value::is_boolean)
                && tool_content(
                    &item["output"],
                    &["input_text", "output_text", "text"],
                    failed_output(item, true),
                    "input_image",
                )
        }
        Some(kind @ ("function_call" | "custom_tool_call")) => {
            let custom = kind == "custom_tool_call";
            let arguments = if custom { "input" } else { "arguments" };
            keys(
                item,
                &[
                    "type",
                    "call_id",
                    "name",
                    arguments,
                    "status",
                    "id",
                    "namespace",
                ],
            ) && item["call_id"].is_string()
                && item["name"].is_string()
                && (!custom || bridge)
                // Responses normalization serializes object arguments exactly;
                // custom inputs remain opaque strings, never JSON coercions.
                && (item[arguments].is_string() || (!custom && item[arguments].is_object()))
                && item
                    .get("namespace")
                    .is_none_or(|v| bridge && v.as_str().is_some_and(super::namespace::valid_name))
        }
        None | Some("message") => {
            keys(item, &["type", "role", "content", "status", "id"])
                && matches!(
                    item["role"].as_str(),
                    Some("system" | "developer" | "user" | "assistant")
                )
                && content_with_citations(
                    &item["content"],
                    &["input_text", "output_text", "text"],
                    false,
                    (item["role"] == "user").then_some("input_image"),
                    compat
                        && item["role"] == "assistant"
                        && item["id"]
                            .as_str()
                            .is_some_and(|id| id.starts_with("msg_resp_dots_")),
                )
        }
        // Unrecognized records must not disappear or masquerade as function results.
        _ => false,
    }
}

fn codex_new_task(item: &Value) -> bool {
    fn agent_path(path: &str) -> bool {
        path == "/root"
            || (path.len() <= 256
                && path.strip_prefix("/root/").is_some_and(|suffix| {
                    suffix.split('/').all(|segment| {
                        !segment.is_empty()
                            && segment
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                    })
                }))
    }
    if !keys(item, &["type", "id", "author", "recipient", "content"])
        || !item["id"]
            .as_str()
            .and_then(|id| id.strip_prefix("amsg_"))
            .is_some_and(|id| id.len() == 36 && uuid::Uuid::parse_str(id).is_ok())
    {
        return false;
    }
    let (Some(author), Some(recipient)) = (item["author"].as_str(), item["recipient"].as_str())
    else {
        return false;
    };
    if !agent_path(author)
        || !agent_path(recipient)
        || !recipient
            .strip_prefix(author)
            .and_then(|tail| tail.strip_prefix('/'))
            .is_some_and(|child| !child.is_empty() && !child.contains('/'))
    {
        return false;
    }
    let Some([header, payload]) = item["content"].as_array().map(Vec::as_slice) else {
        return false;
    };
    keys(header, &["type", "text"])
        && header["type"] == "input_text"
        && header["text"]
            == format!(
                "Message Type: NEW_TASK\nTask name: {recipient}\nSender: {author}\nPayload:\n"
            )
        && keys(payload, &["type", "encrypted_content"])
        && payload["type"] == "encrypted_content"
        && payload["encrypted_content"]
            .as_str()
            .is_some_and(|text| !text.trim().is_empty() && text.len() <= 1024 * 1024)
}

pub(super) fn project_new_task(message: &CanonicalMessage) -> Option<CanonicalMessage> {
    // The raw input validator admits this pair only inside the observed NEW_TASK
    // envelope. Despite the wire name, the installed client puts the literal
    // task in this slot. Keep both parts together without granting system role.
    let [ContentPart::Text { text }, ContentPart::Raw { value }] = message.content.as_slice()
    else {
        return None;
    };
    if message.role != MessageRole::User || value["type"] != "encrypted_content" {
        return None;
    }
    let task = value["encrypted_content"].as_str()?;
    let mut projected = message.clone();
    projected.content = vec![ContentPart::Text {
        text: format!("{text}{task}"),
    }];
    Some(projected)
}
