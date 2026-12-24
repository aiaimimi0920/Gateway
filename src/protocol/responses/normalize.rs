use serde_json::Value;

use crate::error::GatewayError;
use crate::protocol::canonical::{
    CanonicalMessage, CanonicalRelayRequest, CanonicalTool, CanonicalToolCall, ContentPart,
    EndpointKind, MessageRole, ProtocolFamily,
};

use super::normalize_arguments_value;

/// Only native replay preserves computer actions, screenshots and safety acknowledgements.
pub(crate) fn reject_native_computer_repack(
    req: &CanonicalRelayRequest,
) -> Result<(), GatewayError> {
    if req.endpoint_kind == EndpointKind::Responses
        && req.raw_body["input"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                matches!(
                    item["type"].as_str(),
                    Some("computer_call" | "computer_call_output")
                )
            })
        })
    {
        return Err(GatewayError::bad_request(
            "Computer tool history requires native Responses replay",
        ));
    }
    Ok(())
}

/// Normalize an OpenAI Responses API request body into a
/// [`CanonicalRelayRequest`].
pub fn normalize_responses(body: Value) -> Result<CanonicalRelayRequest, GatewayError> {
    super::modes::validate(&body["reasoning"])?;
    let model = body
        .get("model")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let stream = body
        .get("stream")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let previous_response_id = body
        .get("previous_response_id")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let mut messages: Vec<CanonicalMessage> = Vec::new();

    if let Some(instructions) = body.get("instructions").and_then(|v| v.as_str()) {
        if !instructions.is_empty() {
            messages.push(CanonicalMessage {
                role: MessageRole::System,
                content: vec![ContentPart::Text {
                    text: instructions.to_string(),
                }],
                name: None,
                tool_call_id: None,
                tool_calls: vec![],
            });
        }
    }

    match body.get("input") {
        Some(Value::String(s)) => {
            messages.push(CanonicalMessage {
                role: MessageRole::User,
                content: vec![ContentPart::Text { text: s.clone() }],
                name: None,
                tool_call_id: None,
                tool_calls: vec![],
            });
        }
        Some(Value::Array(arr)) => {
            let items = super::input_call_ids::canonical_input(&body, arr)?;
            for item in items.iter() {
                if item["type"] == "configuration_update" {
                    super::modes::validate(&item["reasoning"])?;
                }
                messages.extend(normalize_responses_input_item(item)?);
            }
        }
        Some(other) => {
            messages.push(CanonicalMessage {
                role: MessageRole::User,
                content: vec![ContentPart::Raw {
                    value: other.clone(),
                }],
                name: None,
                tool_call_id: None,
                tool_calls: vec![],
            });
        }
        None => {
            return Err(GatewayError::bad_request(
                "Responses API request missing `input` field",
            ));
        }
    }

    let mut extra = std::collections::HashMap::new();
    for key in &[
        "temperature",
        "max_output_tokens",
        "top_p",
        "text",
        "store",
        "parallel_tool_calls",
        "include",
    ] {
        if let Some(v) = body.get(*key) {
            extra.insert(key.to_string(), v.clone());
        }
    }

    let explicit_session_key = body
        .get("user")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    Ok(CanonicalRelayRequest {
        protocol_family: ProtocolFamily::OpenAi,
        endpoint_kind: EndpointKind::Responses,
        requested_model: model,
        stream,
        messages,
        tools: parse_responses_tools(body.get("tools")),
        tool_choice: body.get("tool_choice").cloned(),
        reasoning: body.get("reasoning").cloned(),
        metadata: body
            .get("metadata")
            .and_then(Value::as_object)
            .map(|map| map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
        raw_body: body,
        previous_response_id,
        explicit_session_key,
        extra,
    })
}

fn normalize_responses_input_item(item: &Value) -> Result<Vec<CanonicalMessage>, GatewayError> {
    let item_type = item.get("type").and_then(|value| value.as_str());
    match item_type {
        // Native replay uses raw_body. Neither record is a conversational turn.
        Some("reasoning" | "additional_tools" | "web_search_call") => Ok(vec![]),
        Some("function_call_output")
        | Some("custom_tool_call_output")
        | Some("local_shell_call_output") => Ok(vec![CanonicalMessage {
            role: MessageRole::Tool,
            content: parse_responses_output_content(item.get("output")),
            name: None,
            tool_call_id: item
                .get(if item_type == Some("local_shell_call_output") {
                    "id"
                } else {
                    "call_id"
                })
                .and_then(|value| value.as_str())
                .map(str::to_string),
            tool_calls: vec![],
        }]),
        Some("function_call") | Some("custom_tool_call") | Some("local_shell_call") => {
            let is_custom = item_type == Some("custom_tool_call");
            let is_shell = item_type == Some("local_shell_call");
            Ok(vec![CanonicalMessage {
                role: MessageRole::Assistant,
                content: vec![],
                name: None,
                tool_call_id: None,
                tool_calls: vec![CanonicalToolCall {
                    id: item
                        .get("call_id")
                        .or_else(|| item.get("id"))
                        .and_then(|value| value.as_str())
                        .map(str::to_string),
                    call_type: if is_shell {
                        "function".to_string()
                    } else {
                        item_type.unwrap_or("function").to_string()
                    },
                    name: item
                        .get("name")
                        .and_then(|value| value.as_str())
                        .or_else(|| is_shell.then_some("local_shell"))
                        .map(str::to_string),
                    arguments: item
                        .get(if is_custom { "input" } else { "arguments" })
                        .or_else(|| is_shell.then(|| item.get("action")).flatten())
                        .map(normalize_arguments_value),
                    raw: item
                        .as_object()
                        .map(|map| map.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                        .unwrap_or_default(),
                }],
            }])
        }
        _ => {
            let role_str = item.get("role").and_then(|v| v.as_str()).unwrap_or("user");
            let role = match role_str {
                "system" | "developer" => MessageRole::System,
                "assistant" => MessageRole::Assistant,
                _ => MessageRole::User,
            };

            let content = match item.get("content") {
                Some(Value::String(s)) => vec![ContentPart::Text { text: s.clone() }],
                Some(Value::Array(parts)) => parts
                    .iter()
                    .filter_map(parse_responses_content_part)
                    .collect(),
                Some(other) => vec![ContentPart::Raw {
                    value: other.clone(),
                }],
                None => vec![],
            };

            Ok(vec![CanonicalMessage {
                role,
                content,
                name: None,
                tool_call_id: None,
                tool_calls: vec![],
            }])
        }
    }
}

fn parse_responses_content_part(part: &Value) -> Option<ContentPart> {
    match part.get("type").and_then(|value| value.as_str()) {
        Some("input_image")
            if part.get("image_url").is_some_and(Value::is_string)
                && part.get("detail").is_none_or(Value::is_string)
                && part.as_object().is_some_and(|o| {
                    o.keys()
                        .all(|key| matches!(key.as_str(), "type" | "image_url" | "detail"))
                }) =>
        {
            Some(ContentPart::ImageUrl {
                image_url: part["image_url"]
                    .as_str()
                    .expect("checked image URL")
                    .to_owned(),
                detail: part
                    .get("detail")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            })
        }
        Some("input_text") | Some("output_text") | Some("text") => part
            .get("text")
            .and_then(|value| value.as_str())
            .map(|text| ContentPart::Text {
                text: text.to_string(),
            }),
        _ => Some(ContentPart::Raw {
            value: part.clone(),
        }),
    }
}

fn parse_responses_output_content(output: Option<&Value>) -> Vec<ContentPart> {
    match output {
        None | Some(Value::Null) => vec![],
        Some(Value::String(text)) => vec![ContentPart::Text { text: text.clone() }],
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(parse_responses_content_part)
            .collect(),
        Some(other) => vec![ContentPart::Raw {
            value: other.clone(),
        }],
    }
}

fn parse_responses_tools(raw: Option<&Value>) -> Vec<CanonicalTool> {
    let arr = match raw.and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return vec![],
    };

    arr.iter()
        .map(|tool| {
            let is_function = tool.get("type").and_then(|value| value.as_str()) == Some("function");
            let function = if is_function {
                tool.get("function").or(Some(tool))
            } else {
                Some(tool)
            };

            CanonicalTool {
                tool_type: tool
                    .get("type")
                    .and_then(|value| value.as_str())
                    .unwrap_or("function")
                    .to_string(),
                name: function
                    .and_then(|value| value.get("name"))
                    .and_then(|value| value.as_str())
                    .map(str::to_string),
                description: function
                    .and_then(|value| value.get("description"))
                    .and_then(|value| value.as_str())
                    .map(str::to_string),
                input_schema: function
                    .and_then(|value| {
                        value
                            .get("parameters")
                            .or_else(|| value.get("input_schema"))
                    })
                    .cloned(),
                raw: tool
                    .as_object()
                    .map(|map| {
                        map.iter()
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        })
        .collect()
}
