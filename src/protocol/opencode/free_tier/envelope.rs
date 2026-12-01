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
/// 第一条 system/developer 消息的下标与正文；没有时返回空下标与空正文。
pub(crate) fn first_system_text(object: &Map<String, Value>) -> (Option<usize>, String) {
    let Some(Value::Array(messages)) = object.get("messages") else {
        return (None, String::new());
    };
    let index = messages.iter().position(|message| {
        matches!(
            message.get("role").and_then(Value::as_str),
            Some("system") | Some("developer")
        )
    });
    match index {
        Some(index) => (Some(index), text_of(&messages[index]["content"])),
        None => (None, String::new()),
    }
}

/// 把合并后的系统正文写回原位置；缺省时插到消息数组最前。
pub(crate) fn write_system_message(
    object: &mut Map<String, Value>,
    index: Option<usize>,
    text: String,
) {
    let Some(Value::Array(messages)) = object.get_mut("messages") else {
        return;
    };
    match index {
        Some(index) => {
            if let Some(Value::Object(map)) = messages.get_mut(index) {
                map.insert("role".to_owned(), Value::String("system".to_owned()));
                map.insert("content".to_owned(), Value::String(text));
            }
        }
        None => messages.insert(0, json!({ "role": "system", "content": text })),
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

/// 渲染官方 13 个内置工具的指定形状（OpenAI `function` 包裹 / Anthropic 扁平定义）。
pub(crate) fn official_tools(shape: ToolShape) -> Vec<Value> {
    let manifest = official_manifest();
    OFFICIAL_TOOL_NAMES
        .iter()
        .filter_map(|name| manifest.get(*name).map(|entry| (*name, entry)))
        .map(|(name, entry)| match shape {
            ToolShape::OpenAi => json!({
                "type": "function",
                "function": {
                    "name": name,
                    "description": entry.get("description").cloned().unwrap_or(Value::Null),
                    "parameters": entry.get("parameters").cloned().unwrap_or(Value::Null),
                }
            }),
            ToolShape::Anthropic => json!({
                "name": name,
                "description": entry.get("description").cloned().unwrap_or(Value::Null),
                "input_schema": entry.get("parameters").cloned().unwrap_or(Value::Null),
            }),
        })
        .collect()
}

/// 取出工具定义里调用方写的名字；Responses 内置工具没有 `function` 层时回落扁平 `name`。
pub(crate) fn tool_name(shape: ToolShape, tool: &Value) -> Option<String> {
    match shape {
        ToolShape::OpenAi => tool
            .pointer("/function/name")
            .and_then(Value::as_str)
            .map(str::to_owned),
        ToolShape::Anthropic => tool.get("name").and_then(Value::as_str).map(str::to_owned),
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
