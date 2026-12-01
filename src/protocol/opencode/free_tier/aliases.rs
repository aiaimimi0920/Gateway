//! OpenCode 匿名免费层的工具名别名表与响应侧还原。
//!
//! 免费模型的上游门禁会字面拒绝仍携带其他客户端词汇（`clint_`）的请求体，因此调用方
//! 工具在发送前改名为 `mcp_<12 hex>`（对齐 opencode2api `ToolRenames`）。映射按请求
//! 生成、只存在内存里，绝不放进 HTTP 头或落盘，避免泄露调用方工具名。
//!
//! 还原只改协议规定的工具名位置（Chat `tool_calls`、Responses `function_call`/
//! `custom_tool_call`、Anthropic `tool_use`），任意文本里出现的同形字符串保持原样。

use std::collections::HashMap;

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// 线上别名前缀：既是官方词汇，也覆盖 MCP 客户端的 `mcp__<server>__<tool>` 形态。
const PREFIX: &str = "mcp_";
const DIGEST_HEX: usize = 12;
const MAX_ALIASES: usize = 256;

/// 一次免费层请求的工具名映射；找不到表的响应按原字节透传。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ToolRenames {
    pairs: Vec<(String, String)>,
}

impl ToolRenames {
    pub(crate) fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// 注册调用方工具，返回线上别名。冲突时追加 `_2`、`_3`…，仍保持可逆。
    pub(super) fn try_add(&mut self, client: &str) -> Result<String, crate::error::GatewayError> {
        if let Some((wire, _)) = self.pairs.iter().find(|(_, c)| c == client) {
            return Ok(wire.clone());
        }
        if self.pairs.len() >= MAX_ALIASES {
            return Err(crate::error::GatewayError::bad_request(
                "Anonymous OpenCode requests support at most 256 distinct caller tool names.",
            )
            .with_code("opencode_free_tool_limit"));
        }
        let base = alias_for(client);
        let mut wire = base.clone();
        let mut suffix = 2;
        while self.pairs.iter().any(|(w, _)| *w == wire) {
            wire = format!("{base}_{suffix}");
            suffix += 1;
        }
        self.pairs.push((wire.clone(), client.to_owned()));
        Ok(wire)
    }

    #[cfg(test)]
    pub(super) fn add(&mut self, client: &str) -> String {
        self.try_add(client).unwrap()
    }

    /// 请求侧 `原名 -> 线上别名` 的检索索引；每次请求只建一次。
    pub(crate) fn pairs_for_lookup(&self) -> HashMap<&str, &str> {
        self.pairs
            .iter()
            .map(|(w, c)| (c.as_str(), w.as_str()))
            .collect()
    }

    /// 把线上别名精确解析回调用方原名（单测核验使用）。
    #[cfg(test)]
    pub(crate) fn resolve(&self, wire: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(w, _)| w == wire)
            .map(|(_, c)| c.as_str())
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.pairs.len()
    }

    fn as_map(&self) -> HashMap<&str, &str> {
        self.pairs
            .iter()
            .map(|(w, c)| (w.as_str(), c.as_str()))
            .collect()
    }
}

/// 第 1 个调用方工具用 12 hex 摘要；其后同名冲突由 [`ToolRenames::try_add`] 加后缀。
pub(crate) fn alias_for(client: &str) -> String {
    let digest = hex::encode(Sha256::digest(client.as_bytes()));
    format!("{PREFIX}{}", &digest[..DIGEST_HEX])
}

#[cfg(test)]
fn is_alias_shaped(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(PREFIX) else {
        return false;
    };
    let (hex, suffix) = match rest.split_once('_') {
        Some((hex, tail)) => (hex, Some(tail)),
        None => (rest, None),
    };
    hex.len() == DIGEST_HEX
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
        && suffix.is_none_or(|tag| {
            tag.len() <= 6 && tag.bytes().all(|b| b.is_ascii_digit()) && !tag.starts_with('0')
        })
}

/// 快速路径：只有可能携带工具名的帧才解析 JSON，避免普通文本增量被反复解码。
pub(crate) fn may_carry_tool_name(frame: &[u8]) -> bool {
    [
        b"mcp_".as_slice(),
        b"\"tool_calls\"",
        b"\"function_call\"",
        b"\"custom_tool_call\"",
        b"\"tool_use\"",
        b"\"server_tool_use\"",
    ]
    .iter()
    .any(|needle| contains(frame, needle))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// 按协议区分响应侧工具名位置。Chat 与 Responses 共用 `function` 形态，
/// Anthropic Messages 使用 `tool_use` 内容块。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wire {
    Chat,
    Responses,
    Messages,
}

/// 原地还原响应中的工具名；返回是否有改动。未找到映射的位置保持原样。
pub(crate) fn restore_json(wire: Wire, renames: &ToolRenames, value: &mut Value) -> bool {
    if renames.is_empty() {
        return false;
    }
    let map = renames.as_map();
    match wire {
        Wire::Chat => chat_choices(value, &map),
        Wire::Responses => responses_items(value, &map),
        Wire::Messages => messages_content(value, &map),
    }
}

fn rename(map: &mut Map<String, Value>, key: &str, aliases: &HashMap<&str, &str>) -> bool {
    let Some(Value::String(current)) = map.get(key) else {
        return false;
    };
    let Some(original) = aliases.get(current.as_str()) else {
        return false;
    };
    let original = (*original).to_owned();
    map.insert(key.to_owned(), Value::String(original));
    true
}

fn chat_choices(value: &mut Value, aliases: &HashMap<&str, &str>) -> bool {
    let mut changed = false;
    for choice in containers(value, "choices") {
        for slot in ["message", "delta"] {
            let Some(carrier) = choice.get_mut(slot).and_then(Value::as_object_mut) else {
                continue;
            };
            if let Some(calls) = carrier.get_mut("tool_calls").and_then(Value::as_array_mut) {
                for function in calls.iter_mut().filter_map(|call| call.get_mut("function")) {
                    changed |= function
                        .as_object_mut()
                        .is_some_and(|f| rename(f, "name", aliases));
                }
            }
            if let Some(function) = carrier
                .get_mut("function_call")
                .and_then(Value::as_object_mut)
            {
                changed |= rename(function, "name", aliases);
            }
        }
    }
    changed
}

fn responses_items(value: &mut Value, aliases: &HashMap<&str, &str>) -> bool {
    let mut changed = false;
    let mut pending = vec![value];
    while let Some(node) = pending.pop() {
        match node {
            Value::Object(map) => {
                let kind = map.get("type").and_then(Value::as_str);
                if matches!(kind, Some("function_call" | "custom_tool_call")) {
                    changed |= rename(map, "name", aliases);
                }
                pending.extend(map.values_mut());
            }
            Value::Array(items) => pending.extend(items.iter_mut()),
            _ => {}
        }
    }
    changed
}

fn messages_content(value: &mut Value, aliases: &HashMap<&str, &str>) -> bool {
    let mut changed = false;
    let mut pending = vec![value];
    while let Some(node) = pending.pop() {
        match node {
            Value::Object(map) => {
                let is_tool_use = map.get("type").and_then(Value::as_str) == Some("tool_use");
                if is_tool_use {
                    changed |= rename(map, "name", aliases);
                }
                pending.extend(map.values_mut());
            }
            Value::Array(items) => pending.extend(items.iter_mut()),
            _ => {}
        }
    }
    changed
}

fn containers<'a>(value: &'a mut Value, key: &str) -> Vec<&'a mut Map<String, Value>> {
    value
        .get_mut(key)
        .and_then(Value::as_array_mut)
        .map(|items| items.iter_mut().filter_map(Value::as_object_mut).collect())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "aliases_tests.rs"]
mod tests;
