//! Decode only declared client calls, and let the same turn repair bounded tool failures.
use super::{bounded_string, failure, CanonicalToolCall, Delta, Events, GatewayError, PendingCall};
use serde_json::Value;

const MAX_TOOL_REJECTIONS: usize = 3;
const MAX_ARGUMENT_BYTES: usize = 256 * 1024;

pub(in crate::upstream::dots) struct RejectedTool {
    pub request_id: String,
    pub message: &'static str,
}

impl Events {
    pub(super) fn tool(&mut self, request: &Value) -> Result<(), GatewayError> {
        let tool = request.get("itemToolCall").ok_or_else(|| {
            failure(
                "dots_unsupported_server_request",
                "Dots 请求了未开放的云端工具或审批。",
            )
        })?;
        let params = tool
            .get("params")
            .ok_or_else(|| failure("dots_tool_invalid", "Dots 工具参数无效。"))?;
        if !self.correlate(params)? {
            return Ok(());
        }
        if params
            .get("namespace")
            .is_some_and(|namespace| namespace.as_str() != Some(""))
        {
            return Err(failure(
                "dots_tool_namespace",
                "Dots 返回了未声明命名空间的工具。",
            ));
        }
        let request_id = request_id(tool.get("id"))?;
        if self.answered.contains(&request_id)
            || self.calls.iter().any(|call| call.request_id == request_id)
        {
            return Ok(());
        }
        let alias = bounded_string(params.get("tool"))?;
        if alias == crate::protocol::dots::web_search::ALIAS && self.aliases.contains_key(alias) {
            if self.search_attempts >= super::super::search::MAX_ATTEMPTS {
                return self.reject_tool(
                    params,
                    request_id,
                    "Web search budget exhausted. Continue without further searches.",
                );
            }
            let Some(query) = super::super::search::argument(&params["arguments"]) else {
                return self.reject_tool(
                    params,
                    request_id,
                    "Web search did not run: supply a single short public query.",
                );
            };
            if params["threadId"].as_str() != Some(self.thread.as_str())
                || params["turnId"].as_str() != Some(self.turn.as_str())
            {
                return Err(failure(
                    "dots_tool_invalid",
                    "Dots 搜索请求缺少可核对的线程或回合。",
                ));
            }
            self.search_attempts += 1;
            self.used_tools = true;
            self.search_call = Some(super::super::search::Call { request_id, query });
            return Ok(());
        }
        if self.calls.len() >= 64 {
            return Err(failure("dots_tool_limit", "Dots 单批工具数量超限。"));
        }
        let identity = self
            .aliases
            .get(alias)
            .ok_or_else(|| failure("dots_tool_unknown", "Dots 返回了未声明的工具。"))?;
        if self.serial_tools && !self.calls.is_empty() {
            return self.reject_tool(
                params,
                request_id,
                "Only one client tool call is allowed at a time. Wait for the first tool result.",
            );
        }
        let arguments = match identity.custom {
            Some(format) => format.decode(&params["arguments"]),
            None => function_arguments(params.get("arguments")),
        };
        let Some(arguments) = arguments else {
            return self.reject_tool(
                params,
                request_id,
                "The tool did not run: arguments do not match the declared format or size limit. Correct the arguments or continue without this tool.",
            );
        };
        let custom = identity.custom.is_some();
        if params["threadId"].as_str() != Some(self.thread.as_str())
            || params["turnId"].as_str() != Some(self.turn.as_str())
        {
            return Err(failure(
                "dots_tool_invalid",
                "Dots 工具请求缺少可核对的线程或回合。",
            ));
        }
        let call_id = format!("call_dots_{}", uuid::Uuid::new_v4().simple());
        let call = CanonicalToolCall {
            id: Some(call_id.clone()),
            call_type: if custom {
                "custom_tool_call"
            } else {
                "function"
            }
            .into(),
            name: Some(identity.name.clone()),
            arguments: Some(arguments),
            raw: identity
                .namespace
                .iter()
                .map(|ns| ("namespace".into(), Value::String(ns.clone())))
                .collect(),
        };
        if !(self.desktop_bridge || self.serial_tools) {
            self.updates.push_back(Delta::Tool(call.clone()));
        }
        self.response.tool_calls.push(call);
        self.calls.push(PendingCall {
            request_id,
            call_id,
            alias: alias.into(),
            custom,
        });
        self.used_tools = true;
        self.used_client_tool = true;
        Ok(())
    }

    fn reject_tool(
        &mut self,
        params: &Value,
        request_id: String,
        message: &'static str,
    ) -> Result<(), GatewayError> {
        // A recovery RPC has side effects. An uncorrelated notification is not authority.
        if params["threadId"].as_str() != Some(self.thread.as_str())
            || params["turnId"].as_str() != Some(self.turn.as_str())
        {
            return Err(failure(
                "dots_tool_invalid",
                "Dots 工具请求缺少可核对的线程或回合。",
            ));
        }
        if self.tool_rejections >= MAX_TOOL_REJECTIONS {
            return Err(failure(
                "dots_tool_recovery_limit",
                "Dots 本回合工具恢复次数已达上限。",
            ));
        }
        assert!(
            self.rejected_tool.is_none(),
            "drain rejected tool before polling"
        );
        self.tool_rejections += 1;
        self.rejected_tool = Some(RejectedTool {
            request_id,
            message,
        });
        Ok(())
    }
}

fn function_arguments(value: Option<&Value>) -> Option<String> {
    let arguments = match value? {
        Value::String(text) if text.len() <= MAX_ARGUMENT_BYTES => {
            serde_json::from_str::<Value>(text).ok()?
        }
        value if value.is_object() => value.clone(),
        _ => return None,
    };
    if !arguments.is_object() {
        return None;
    }
    let arguments = arguments.to_string();
    (arguments.len() <= MAX_ARGUMENT_BYTES).then_some(arguments)
}

fn request_id(value: Option<&Value>) -> Result<String, GatewayError> {
    let value = value.ok_or_else(|| failure("dots_tool_invalid", "Dots 工具请求缺少 id。"))?;
    if let Some(integer) = value.get("integer").and_then(Value::as_i64) {
        return Ok(integer.to_string());
    }
    bounded_string(value.get("string").or(Some(value))).map(str::to_string)
}
