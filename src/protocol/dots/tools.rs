//! Alias every client function so cloud built-ins cannot silently shadow local tools.
use super::unsupported;
use crate::{error::GatewayError, protocol::canonical::CanonicalRelayRequest};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub(super) fn prepare(
    req: &CanonicalRelayRequest,
) -> Result<(Vec<Value>, HashMap<String, String>), GatewayError> {
    if req.tools.len() > 128 {
        return Err(unsupported());
    }
    let mut names = HashMap::new();
    let mut seen = HashSet::new();
    let mut specs = Vec::new();
    for (index, tool) in req.tools.iter().enumerate() {
        let name = tool.name.as_deref().ok_or_else(unsupported)?;
        let schema = tool.input_schema.as_ref().ok_or_else(unsupported)?;
        if tool.tool_type != "function"
            || name.is_empty()
            || name.len() > 128
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            || !seen.insert(name)
            || !schema.is_object()
            || serde_json::to_vec(schema).map_err(|_| unsupported())?.len() > 64 * 1024
        {
            return Err(unsupported());
        }
        // strict/deferred/custom tool semantics have no lossless mapping in this contract.
        let raw = serde_json::to_value(&tool.raw).map_err(|_| unsupported())?;
        let function = raw.get("function").unwrap_or(&raw);
        if !raw.as_object().is_some_and(|o| {
            o.keys().all(|key| {
                if raw.get("function").is_some() {
                    matches!(key.as_str(), "type" | "function")
                } else {
                    matches!(
                        key.as_str(),
                        "type" | "name" | "description" | "parameters" | "strict" | "defer_loading"
                    )
                }
            })
        }) || !function.as_object().is_some_and(|o| {
            o.keys().all(|key| {
                matches!(
                    key.as_str(),
                    "type" | "name" | "description" | "parameters" | "strict" | "defer_loading"
                )
            })
        }) || function.get("description").is_some_and(|v| !v.is_string())
            || function.get("strict").is_some_and(|v| v != false)
            || function.get("defer_loading").is_some_and(|v| v != false)
            || raw.get("defer_loading").is_some_and(|v| v != false)
        {
            return Err(unsupported());
        }
        let alias = format!("gateway_tool_{index}");
        specs.push(json!({"function": {
            "name": alias,
            "description": format!("Connected client tool {name}. {}", tool.description.as_deref().unwrap_or("")),
            "inputSchema": schema
        }}));
        names.insert(alias, name.to_owned());
    }
    if req.tool_choice.as_ref().is_some_and(|v| v == "none") {
        specs.clear();
        names.clear();
    }
    Ok((specs, names))
}
