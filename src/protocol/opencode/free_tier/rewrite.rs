//! 请求体改写：工具名别名、历史工具名同步、流式约束。
//!
//! 所有调用方工具名改成 `mcp_<12 hex>`，官方 13 个工具恒追加；响应侧用同一张
//! 别名表还原（见 `aliases`/`stream`）。

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use super::aliases::ToolRenames;
use super::envelope::{
    combine_preamble, official_tools, prepend_chat_system, prepend_text, rename_field, text_of,
    tool_name,
};
use super::forward::ToolShape;
use super::identity::preamble;
use super::{Rewrite, MAX_COMPLETION_TOKENS, OFFICIAL_TOOL_NAMES};
use crate::error::GatewayError;
use crate::protocol::opencode::EndpointKind;

/// 按端点把请求体改写成官方 CLI 形状。返回的映射用于响应侧别名还原。
pub(crate) fn apply(
    endpoint: EndpointKind,
    body: &mut Value,
    model: &str,
) -> Result<Rewrite, GatewayError> {
    validate_choice(endpoint, body)?;
    crate::protocol::opencode::tools::validate(endpoint, body.get("tools"))?;
    let Some(object) = body.as_object_mut() else {
        return Ok(Rewrite::default());
    };
    match endpoint {
        EndpointKind::Messages => apply_messages(object, model),
        EndpointKind::Responses => apply_responses(object, model),
        EndpointKind::Embeddings => Ok(Rewrite::default()),
        _ => apply_chat(object, model),
    }
}

pub(crate) fn validate_choice(endpoint: EndpointKind, object: &Value) -> Result<(), GatewayError> {
    // No named selector or allowlist may accidentally bind to an injected tool.
    // Messages also represents its non-named modes as objects.
    if let Some(choice) = object.get("tool_choice").filter(|v| !v.is_null()) {
        let mode = choice
            .as_str()
            .is_some_and(|s| matches!(s, "none" | "auto" | "required"))
            || (endpoint == EndpointKind::Messages
                && choice.as_object().is_some_and(|v| {
                    matches!(choice["type"].as_str(), Some("auto" | "any" | "none"))
                        && v.keys()
                            .all(|k| matches!(k.as_str(), "type" | "disable_parallel_tool_use"))
                }));
        if !mode {
            return Err(unsupported_choice());
        }
    }
    if object.get("function_call").is_some_and(Value::is_object) {
        return Err(unsupported_choice());
    }
    Ok(())
}

fn unsupported_choice() -> GatewayError {
    GatewayError::bad_request(
        "Anonymous OpenCode requests do not support named tool choices or tool allowlists.",
    )
    .with_code("opencode_free_tool_choice_unsupported")
}

fn apply_chat(object: &mut Map<String, Value>, model: &str) -> Result<Rewrite, GatewayError> {
    let preamble = preamble(model);
    prepend_chat_system(object, &preamble);

    let table = install_tools(object, ToolShape::Chat)?;
    rename_history(object, ToolShape::Chat, &table);
    object.insert("stream".to_owned(), Value::Bool(true));
    // 免费档只接受 max_completion_tokens；同时下发 max_tokens 会被判为旧客户端。
    let legacy_limit = object.remove("max_tokens");
    object
        .entry("max_completion_tokens")
        .or_insert_with(|| legacy_limit.unwrap_or_else(|| Value::from(MAX_COMPLETION_TOKENS)));
    let options = object
        .entry("stream_options")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(map) = options {
        map.insert("include_usage".to_owned(), Value::Bool(true));
    }
    Ok(finish(table))
}

fn apply_messages(object: &mut Map<String, Value>, model: &str) -> Result<Rewrite, GatewayError> {
    let preamble = preamble(model);
    let system = object.entry("system").or_insert_with(|| json!([]));
    prepend_text(system, &preamble);

    let table = install_tools(object, ToolShape::Messages)?;
    rename_history(object, ToolShape::Messages, &table);
    object.insert("stream".to_owned(), Value::Bool(true));
    object
        .entry("max_tokens")
        .or_insert_with(|| Value::from(MAX_COMPLETION_TOKENS));
    Ok(finish(table))
}

fn apply_responses(object: &mut Map<String, Value>, model: &str) -> Result<Rewrite, GatewayError> {
    let preamble = preamble(model);
    let existing = object.get("instructions").map(text_of).unwrap_or_default();
    object.insert(
        "instructions".to_owned(),
        Value::String(combine_preamble(&preamble, &existing)),
    );
    let table = install_tools(object, ToolShape::Responses)?;
    rename_history(object, ToolShape::Responses, &table);
    object.insert("stream".to_owned(), Value::Bool(true));
    object
        .entry("max_output_tokens")
        .or_insert_with(|| Value::from(MAX_COMPLETION_TOKENS));
    Ok(finish(table))
}

fn finish(table: ToolRenames) -> Rewrite {
    Rewrite { table }
}

/// 调用方工具全部改名为 `mcp_<12 hex>` 别名，随后追加官方工具清单。
fn install_tools(
    object: &mut Map<String, Value>,
    shape: ToolShape,
) -> Result<ToolRenames, GatewayError> {
    let caller = object
        .remove("tools")
        .and_then(|value| match value {
            Value::Array(items) => Some(items),
            _ => None,
        })
        .unwrap_or_default();

    // 对齐 opencode2api：工具只要带客户端名字就必须改名，免费档会拒绝仍
    // 携带其它客户端词汇的正文；官方清单恒追加在调用方工具之后。
    let mut tools = Vec::with_capacity(caller.len() + OFFICIAL_TOOL_NAMES.len());
    let mut table = ToolRenames::default();
    for tool in caller {
        let original = tool_name(shape, &tool).ok_or_else(crate::protocol::opencode::invalid)?;
        let alias = table.try_add(&original)?;
        let mut renamed = tool;
        match shape {
            ToolShape::Chat => {
                renamed["function"]["name"] = Value::String(alias);
            }
            ToolShape::Responses | ToolShape::Messages => {
                renamed["name"] = Value::String(alias);
            }
        }
        tools.push(renamed);
    }
    tools.extend(official_tools(shape));

    object.insert("tools".to_owned(), Value::Array(tools));
    // 注入清单只用于上游信封，不授予调用方任何额外工具执行权。
    if table.is_empty() {
        let none = if shape == ToolShape::Messages {
            json!({"type":"none"})
        } else {
            json!("none")
        };
        object.insert("tool_choice".to_owned(), none);
    } else if object.get("tool_choice").is_none_or(Value::is_null) {
        let auto = if shape == ToolShape::Messages {
            json!({"type":"auto"})
        } else {
            json!("auto")
        };
        object.insert("tool_choice".to_owned(), auto);
    }
    Ok(table)
}

/// 把历史消息里的客户端工具名改写成线上别名。
///
/// 多轮工具闭环时，上一轮回复经网关还原成原名后，客户端会把原名写回历史
/// (`tool_calls` / `function_call` / `tool_use`)。若不改写，上游会看到未声明
/// 的工具名，免费档会直接拒绝或让模型拒答。
///
/// Chat 的历史在 `messages`，Responses 的历史在 `input`（字符串或条目数组），
/// 两处都按同一张别名表改写。
fn rename_history(object: &mut Map<String, Value>, shape: ToolShape, table: &ToolRenames) {
    let key = if shape == ToolShape::Responses {
        "input"
    } else {
        "messages"
    };
    let Some(Value::Array(messages)) = object.get_mut(key) else {
        return;
    };
    // 只对偏好 O(1) 的调用形态建索引，避免每条历史都线性扫表。
    let aliases: HashMap<&str, &str> = table.pairs_for_lookup();
    for message in messages.iter_mut() {
        let Some(entry) = message.as_object_mut() else {
            continue;
        };
        match shape {
            ToolShape::Chat => {
                if let Some(function) = entry
                    .get_mut("function_call")
                    .and_then(Value::as_object_mut)
                {
                    rename_field(function, "name", &aliases);
                }
                if let Some(Value::Array(calls)) = entry.get_mut("tool_calls") {
                    for call in calls.iter_mut() {
                        if let Some(function) =
                            call.get_mut("function").and_then(Value::as_object_mut)
                        {
                            rename_field(function, "name", &aliases);
                        }
                    }
                }
            }
            ToolShape::Responses => {
                if entry.get("type").and_then(Value::as_str) == Some("function_call") {
                    rename_field(entry, "name", &aliases);
                }
            }
            ToolShape::Messages => {
                let Some(Value::Array(blocks)) = entry.get_mut("content") else {
                    continue;
                };
                for block in blocks.iter_mut() {
                    let Some(block) = block.as_object_mut() else {
                        continue;
                    };
                    if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                        rename_field(block, "name", &aliases);
                    }
                }
            }
        }
    }
}
