//! OpenCode 三端点的函数工具准入；请求计划和免费层改写共用此事实源。
use super::{invalid, EndpointKind, GatewayError};
use serde_json::Value;

pub(super) fn validate(endpoint: EndpointKind, tools: Option<&Value>) -> Result<(), GatewayError> {
    let Some(tools) = tools else { return Ok(()) };
    if endpoint == EndpointKind::Messages && tools.is_null() {
        return Ok(());
    }
    let items = tools.as_array().ok_or_else(invalid)?;
    for tool in items {
        let function = match endpoint {
            EndpointKind::ChatCompletions if tool["type"] == "function" => tool
                .get("function")
                .filter(|v| v.is_object())
                .ok_or_else(invalid)?,
            EndpointKind::Responses
                if tool["type"] == "function" && tool.get("function").is_none() =>
            {
                tool
            }
            EndpointKind::Messages if tool.get("type").is_none() => tool,
            _ => return Err(invalid()),
        };
        if !function["name"]
            .as_str()
            .is_some_and(|name| !name.trim().is_empty())
        {
            return Err(invalid());
        }
        if endpoint == EndpointKind::Messages {
            if !function["input_schema"].is_object() {
                return Err(invalid());
            }
        } else if function.get("parameters").is_some_and(|v| !v.is_object()) {
            return Err(invalid());
        }
    }
    Ok(())
}
