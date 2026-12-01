//! 官方 CLI 的系统信封与工具清单：`<env>` 之外的 prompt/工具渲染。
//!
//! 官方 13 个内置工具从静态指纹文件渲染；调用方工具改名与别名表由 `rewrite`/`aliases`
//! 负责，这里只提供不依赖别名状态的纯渲染与正文合并工具。

use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::forward::ToolShape;
use super::{OFFICIAL_TOOLS_JSON, OFFICIAL_TOOL_NAMES, PROMPT_MARKER};

/// 官方工具清单条目（工具名 -> 描述与参数），首次使用时解析一次。
pub(crate) fn official_manifest() -> &'static Map<String, Value> {
    static MANIFEST: OnceLock<Map<String, Value>> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        serde_json::from_str::<Map<String, Value>>(OFFICIAL_TOOLS_JSON).unwrap_or_default()
    })
}
/// 在首个高优先级消息中前置正文，保留角色、数组和原有块属性。
pub(crate) fn prepend_chat_system(object: &mut Map<String, Value>, preamble: &str) {
    let Some(Value::Array(messages)) = object.get_mut("messages") else {
        return;
    };
    if let Some(message) = messages
        .iter_mut()
        .find(|m| matches!(m["role"].as_str(), Some("system" | "developer")))
    {
        prepend_text(&mut message["content"], preamble);
    } else {
        messages.insert(0, json!({"role":"system", "content":preamble}));
    }
}

/// 数组前插独立文本块；只读原块以判断重复，不压平原块。
pub(crate) fn prepend_text(value: &mut Value, preamble: &str) {
    if text_of(value).trim_start().starts_with(PROMPT_MARKER) {
        return;
    }
    if let Value::Array(blocks) = value {
        blocks.insert(0, json!({"type":"text", "text":preamble}));
    } else {
        *value = Value::String(combine_preamble(preamble, &text_of(value)));
    }
}

/// 前置官方 prompt 与原始系统正文；已是官方 CLI 正文时不重复前置。
pub(crate) fn combine_preamble(preamble: &str, system_text: &str) -> String {
    if preamble.is_empty() {
        return system_text.to_owned();
    }
    if system_text.trim_start().starts_with(PROMPT_MARKER) {
        return system_text.to_owned();
    }
    if system_text.trim().is_empty() {
        return preamble.to_owned();
    }
    format!("{preamble}\n\n{system_text}")
}

/// 提取字符串或文本分块数组的正文。
pub(crate) fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => String::new(),
    }
}

/// 渲染官方 13 个工具，严格区分 Chat、Responses 和 Messages 的结构。
pub(crate) fn official_tools(shape: ToolShape) -> Vec<Value> {
    let manifest = official_manifest();
    OFFICIAL_TOOL_NAMES
        .iter()
        .filter_map(|name| manifest.get(*name).map(|entry| (*name, entry)))
        .map(|(name, entry)| match shape {
            ToolShape::Chat => json!({
                "type": "function",
                "function": {
                    "name": name,
                    "description": entry.get("description").cloned().unwrap_or(Value::Null),
                    "parameters": entry.get("parameters").cloned().unwrap_or(Value::Null),
                }
            }),
            ToolShape::Responses => json!({
                "type": "function",
                "name": name,
                "description": entry.get("description").cloned().unwrap_or(Value::Null),
                "parameters": entry.get("parameters").cloned().unwrap_or(Value::Null),
            }),
            ToolShape::Messages => json!({
                "name": name,
                "description": entry.get("description").cloned().unwrap_or(Value::Null),
                "input_schema": entry.get("parameters").cloned().unwrap_or(Value::Null),
            }),
        })
        .collect()
}

/// 取出已通过端点准入的调用方函数名。
pub(crate) fn tool_name(shape: ToolShape, tool: &Value) -> Option<String> {
    match shape {
        ToolShape::Chat => tool
            .pointer("/function/name")
            .and_then(Value::as_str)
            .map(str::to_owned),
        ToolShape::Responses | ToolShape::Messages => {
            tool.get("name").and_then(Value::as_str).map(str::to_owned)
        }
    }
}

/// 仅当字段值命中别名表时原位改写，避免把用户正文里同形的字符串一起替换。
pub(crate) fn rename_field(
    container: &mut Map<String, Value>,
    key: &str,
    aliases: &std::collections::HashMap<&str, &str>,
) {
    let Some(Value::String(current)) = container.get(key) else {
        return;
    };
    let Some(alias) = aliases.get(current.as_str()) else {
        return;
    };
    container.insert(key.to_owned(), Value::String((*alias).to_owned()));
}
