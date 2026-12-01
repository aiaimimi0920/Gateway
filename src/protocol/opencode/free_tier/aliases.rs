//! OpenCode 匿名免费层的工具名别名表与响应侧还原。
//!
//! 免费模型的上游门禁会字面拒绝仍携带其他客户端词汇（`clint_`）的请求体，因此调用方
//! 工具在发送前改名为 `mcp_<12 hex>`（对齐 opencode2api `ToolRenames`）。映射按请求
//! 生成、只存在内存里，绝不放进 HTTP 头或落盘，避免泄露调用方工具名。
//!
//! 还原只改协议规定的工具名位置（Chat `tool_calls`、Responses `function_call`/
//! Anthropic `tool_use`），任意文本里出现的同形字符串保持原样。

use std::collections::HashMap;

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// 线上别名前缀：既是官方词汇，也覆盖 MCP 客户端的 `mcp__<server>__<tool>` 形态。
const PREFIX: &str = "mcp_";
const DIGEST_HEX: usize = 12;
const MAX_ALIASES: usize = 256;

/// 一次免费层请求的函数授权表；只有线上别名能解析为调用方工具。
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

    /// 把线上别名精确解析回调用方原名；原名本身不构成线上授权。
    pub(crate) fn resolve(&self, wire: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(w, _)| w == wire)
            .map(|(_, c)| c.as_str())
    }

    pub(super) fn has_prefix(&self, prefix: &str) -> bool {
        self.pairs.iter().any(|(wire, _)| wire.starts_with(prefix))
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

/// 响应侧的三种独立协议。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wire {
    Chat,
    Responses,
    Messages,
}

/// 只还原协议工具位置；未声明或非 function 工具一律拒绝。
pub(crate) fn restore_json(
    wire: Wire,
    renames: &ToolRenames,
    value: &mut Value,
) -> Result<bool, ()> {
    let map = renames.as_map();
    match wire {
        Wire::Chat => chat_choices(value, &map),
        Wire::Responses => responses_items(value, &map),
        Wire::Messages => messages_content(value, &map),
    }
}

fn rename(
    map: &mut Map<String, Value>,
    key: &str,
    aliases: &HashMap<&str, &str>,
) -> Result<bool, ()> {
    let current = map.get(key).and_then(Value::as_str).ok_or(())?;
    let original = aliases.get(current).ok_or(())?;
    let original = (*original).to_owned();
    map.insert(key.to_owned(), Value::String(original));
    Ok(true)
}

fn chat_choices(value: &mut Value, aliases: &HashMap<&str, &str>) -> Result<bool, ()> {
    let mut changed = false;
    for choice in containers(value, "choices") {
        for slot in ["message", "delta"] {
            let Some(carrier) = choice.get_mut(slot).and_then(Value::as_object_mut) else {
                continue;
            };
            if let Some(calls) = carrier.get_mut("tool_calls").and_then(Value::as_array_mut) {
                for function in calls.iter_mut().filter_map(|call| call.get_mut("function")) {
                    let function = function.as_object_mut().ok_or(())?;
                    if function.contains_key("name") {
                        changed |= rename(function, "name", aliases)?;
                    }
                }
            }
            if let Some(function) = carrier
                .get_mut("function_call")
                .and_then(Value::as_object_mut)
            {
                if function.contains_key("name") {
                    changed |= rename(function, "name", aliases)?;
                }
            }
        }
    }
    Ok(changed)
}

fn responses_items(value: &mut Value, aliases: &HashMap<&str, &str>) -> Result<bool, ()> {
    let mut changed = false;
    if let Some(item) = value.get_mut("item") {
        changed |= response_item(item, aliases)?;
    }
    for carrier in ["response", ""] {
        let body = if carrier.is_empty() {
            Some(&mut *value)
        } else {
            value.get_mut(carrier)
        };
        let Some(body) = body else { continue };
        if let Some(items) = body.get_mut("output").and_then(Value::as_array_mut) {
            for item in items {
                changed |= response_item(item, aliases)?;
            }
        }
    }
    Ok(changed)
}

fn response_item(item: &mut Value, aliases: &HashMap<&str, &str>) -> Result<bool, ()> {
    let kind = item["type"].as_str().ok_or(())?;
    if kind == "function_call" {
        return rename(item.as_object_mut().ok_or(())?, "name", aliases);
    }
    if kind.ends_with("_call") || kind.starts_with("mcp_") {
        return Err(());
    }
    Ok(false)
}

fn messages_content(value: &mut Value, aliases: &HashMap<&str, &str>) -> Result<bool, ()> {
    let mut changed = false;
    if let Some(block) = value.get_mut("content_block") {
        changed |= message_block(block, aliases)?;
    }
    for carrier in ["message", ""] {
        let body = if carrier.is_empty() {
            Some(&mut *value)
        } else {
            value.get_mut(carrier)
        };
        let Some(body) = body else { continue };
        if let Some(blocks) = body.get_mut("content").and_then(Value::as_array_mut) {
            for block in blocks {
                changed |= message_block(block, aliases)?;
            }
        }
    }
    Ok(changed)
}

fn message_block(block: &mut Value, aliases: &HashMap<&str, &str>) -> Result<bool, ()> {
    match block["type"].as_str() {
        Some("tool_use") => rename(block.as_object_mut().ok_or(())?, "name", aliases),
        Some(kind) if kind == "server_tool_use" || kind.ends_with("_tool_result") => Err(()),
        _ => Ok(false),
    }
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
