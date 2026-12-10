//! Strict boundary for flattening Codex namespace declarations into ASB functions.
use super::{unsupported_detail, CustomInput};
use crate::{error::GatewayError, protocol::canonical::CanonicalRelayRequest};
use serde::Serialize;
use serde_json::Value;

#[cfg(test)]
tokio::task_local! {
    pub(crate) static TEST_DESKTOP_TOOLS: bool;
}

pub(crate) fn desktop_tool_bridge_enabled() -> bool {
    #[cfg(test)]
    if let Ok(enabled) = TEST_DESKTOP_TOOLS.try_with(|enabled| *enabled) {
        return enabled;
    }
    !matches!(
        std::env::var("GATEWAY_DOTS_DESKTOP_TOOL_BRIDGE").as_deref(),
        Ok("0")
    )
}

#[derive(Eq, Hash, PartialEq, Clone, Serialize)]
pub(crate) struct ToolIdentity {
    pub namespace: Option<String>,
    pub name: String,
    pub custom: Option<CustomInput>,
}

#[cfg(test)]
impl From<&str> for ToolIdentity {
    fn from(name: &str) -> Self {
        Self {
            namespace: None,
            name: name.into(),
            custom: None,
        }
    }
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

pub(super) fn only_keys(value: &Value, keys: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.keys().all(|key| keys.contains(&key.as_str())))
}

pub(super) fn inline(req: &CanonicalRelayRequest) -> Result<&[Value], GatewayError> {
    let mut declarations = req.raw_body["input"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["type"] == "additional_tools");
    let Some(item) = declarations.next() else {
        return Ok(&[]);
    };
    if declarations.next().is_some()
        || !only_keys(item, &["type", "role", "id", "tools"])
        || item["role"] != "developer"
        || item
            .get("id")
            .is_some_and(|v| !v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 256))
    {
        return Err(unsupported_detail(
            "Invalid or repeated `additional_tools` declaration.",
        ));
    }
    item["tools"]
        .as_array()
        .filter(|tools| !tools.is_empty() && tools.len() <= 128)
        .map(Vec::as_slice)
        .ok_or_else(|| unsupported_detail("Invalid `additional_tools.tools` array."))
}

pub(super) fn group(value: &Value) -> Result<(&str, &str, &[Value]), GatewayError> {
    let invalid = || unsupported_detail("Invalid namespace tool definition.");
    if !only_keys(value, &["type", "name", "description", "tools"]) || value["type"] != "namespace"
    {
        return Err(invalid());
    }
    let name = value["name"]
        .as_str()
        .filter(|name| valid_name(name))
        .ok_or_else(invalid)?;
    let description = match value.get("description") {
        Some(value) => value
            .as_str()
            .filter(|description| description.len() <= 64 * 1024)
            .ok_or_else(invalid)?,
        None => "",
    };
    let tools = value["tools"]
        .as_array()
        .filter(|tools| !tools.is_empty() && tools.len() <= 128)
        .ok_or_else(invalid)?;
    Ok((name, description, tools))
}
