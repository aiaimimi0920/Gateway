//! ASB lifecycle metadata does not authorize or complete a client tool request.
use super::{failure, GatewayError, ToolIdentity};
use serde_json::Value;
use std::collections::HashMap;

pub(super) fn validate_item(
    value: Option<&Value>,
    aliases: &HashMap<String, ToolIdentity>,
) -> Result<(), GatewayError> {
    let item = value
        .and_then(Value::as_object)
        .ok_or_else(|| failure("dots_item_invalid", "Dots 条目无效。"))?;
    // Validate the semantic payload, not the ASB envelope's timestamps.
    let mut semantic = item
        .keys()
        .filter(|key| !matches!(key.as_str(), "startedAtMs" | "completedAtMs"));
    let supported = match semantic.next().map(String::as_str) {
        Some("agentMessage" | "reasoning" | "userMessage") => true,
        Some("dynamicToolCall") => item["dynamicToolCall"].as_object().is_some_and(|tool| {
            tool.get("tool")
                .and_then(Value::as_str)
                .is_some_and(|alias| aliases.contains_key(alias))
                && tool
                    .get("namespace")
                    .is_none_or(|namespace| namespace.as_str() == Some(""))
        }),
        _ => false,
    };
    if !supported || semantic.next().is_some() {
        return Err(failure(
            "dots_item_unsupported",
            "Dots 返回了本渠道未开放的云端工具或媒体条目。",
        ));
    }
    Ok(())
}
