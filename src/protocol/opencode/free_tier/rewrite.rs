//! 请求体改写：工具名别名、历史工具名同步、流式约束。
//!
//! 所有调用方工具名改成 `mcp_<12 hex>`，官方 13 个工具恒追加；响应侧用同一张
//! 别名表还原（见 `aliases`/`stream`）。

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use super::aliases::ToolRenames;
use super::envelope::{
    combine_preamble, first_system_text, official_tools, rename_field, text_of, tool_name,
    write_system_message,
};
use super::forward::ToolShape;
use super::identity::preamble;
use super::{Rewrite, MAX_COMPLETION_TOKENS, OFFICIAL_TOOL_NAMES, PROMPT_MARKER};
use crate::error::GatewayError;
use crate::protocol::opencode::EndpointKind;

/// 按端点把请求体改写成官方 CLI 形状。返回的映射用于响应侧别名还原。
pub(crate) fn apply(
    endpoint: EndpointKind,
    body: &mut Value,
    model: &str,
) -> Result<Rewrite, GatewayError> {
    validate_choice(endpoint, body)?;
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
    let (index, system_text) = first_system_text(object);
    let combined = combine_preamble(&preamble, &system_text);
    write_system_message(object, index, combined);

    let table = install_tools(object, ToolShape::OpenAi)?;
    rename_history(object, ToolShape::OpenAi, &table);
    object.insert("stream".to_owned(), Value::Bool(true));
    object.insert(
        "max_completion_tokens".to_owned(),
        Value::from(MAX_COMPLETION_TOKENS),
    );
    // 免费档只接受 max_completion_tokens；同时下发 max_tokens 会被判为旧客户端。
    object.remove("max_tokens");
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
    let existing = object.remove("system");
    let text = existing.as_ref().map(text_of).unwrap_or_default();
    let merged = json!([{ "type": "text", "text": combine_preamble(&preamble, &text) }]);
    if text.trim_start().starts_with(PROMPT_MARKER) {
        if let Some(original) = existing {
            object.insert("system".to_owned(), original);
        }
    } else {
        object.insert("system".to_owned(), merged);
    }

    let table = install_tools(object, ToolShape::Anthropic)?;
    rename_history(object, ToolShape::Anthropic, &table);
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
    let table = install_tools(object, ToolShape::OpenAi)?;
    rename_history(object, ToolShape::OpenAi, &table);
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
        let Some(original) = client_tool_name(shape, &tool) else {
            // 没有客户端名字的条目（Responses 内置工具，如 `web_search`）保持原样。
            tools.push(tool);
            continue;
        };
        let alias = table.try_add(&original)?;
        let mut renamed = tool;
        match shape {
            ToolShape::OpenAi => {
                if let Some(field) = renamed.pointer_mut("/function/name") {
                    *field = Value::String(alias.clone());
                } else if let Some(map) = renamed.as_object_mut() {
                    map.insert("name".to_owned(), Value::String(alias.clone()));
                }
            }
            ToolShape::Anthropic => {
                if let Some(map) = renamed.as_object_mut() {
                    map.insert("name".to_owned(), Value::String(alias.clone()));
                }
            }
        }
        tools.push(renamed);
    }
    tools.extend(official_tools(shape));

    object.insert("tools".to_owned(), Value::Array(tools));
    // tool_choice 不按调用方工具数量重置：官方工具始终可用，`none` 会让
    // 模型无法调用任何工具，`auto` 又会覆盖调用方的显式选择。
    if !table.is_empty() && !object.contains_key("tool_choice") {
        object.insert("tool_choice".to_owned(), Value::String("auto".to_owned()));
    }
    Ok(table)
}

/// 调用方工具名：Chat 取 `/function/name`，Anthropic 取扁平 `name`。
///
/// Responses 的扁平 `{type,name}` 工具与内置工具同形，只用 [`client_tool_name`]
/// 区分：`function`/`custom` 才算调用方工具，其余（如 `web_search`）原样透传。
fn client_tool_name(shape: ToolShape, tool: &Value) -> Option<String> {
    if shape == ToolShape::OpenAi && tool.get("function").is_none() {
        return match tool.get("type").and_then(Value::as_str) {
            Some("function" | "custom") => {
                tool.get("name").and_then(Value::as_str).map(str::to_owned)
            }
            _ => None,
        };
    }
    tool_name(shape, tool)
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
    let key = if shape == ToolShape::OpenAi && object.contains_key("instructions") {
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
            ToolShape::OpenAi => {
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
                // Responses 的 `input[]` 条目：`function_call` / `custom_tool_call`
                // 是扁平 `{type,name,call_id,...}`，没有 `function` 包裹层。
                if matches!(
                    entry.get("type").and_then(Value::as_str),
                    Some("function_call" | "custom_tool_call")
                ) {
                    rename_field(entry, "name", &aliases);
                }
            }
            ToolShape::Anthropic => {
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
