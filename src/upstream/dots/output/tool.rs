//! Public Responses tool item shape for function and raw-string custom calls.
use super::{escaped_size, failure, Item, Projection};
use crate::{error::GatewayError, protocol::canonical::CanonicalToolCall};
use serde_json::{json, Value};

pub(super) fn wire(
    call: &CanonicalToolCall,
) -> (&'static str, &'static str, &'static str, &'static str) {
    if call.call_type == "custom_tool_call" {
        (
            "custom_tool_call",
            "input",
            "response.custom_tool_call_input.delta",
            "response.custom_tool_call_input.done",
        )
    } else {
        (
            "function_call",
            "arguments",
            "response.function_call_arguments.delta",
            "response.function_call_arguments.done",
        )
    }
}

pub(super) fn item(id: &str, call: &CanonicalToolCall, status: &str) -> Value {
    let (kind, field, _, _) = wire(call);
    let mut value = json!({
        "id":id,"type":kind,"status":status,"call_id":call.id,"name":call.name
    });
    value[field] = json!(call.arguments);
    if let Some(namespace) = call.raw.get("namespace") {
        value["namespace"] = namespace.clone();
    }
    value
}

pub(super) fn chat_tool(call: &CanonicalToolCall) -> Value {
    json!({"id":call.id,"type":"function","function":{"name":call.name,"arguments":call.arguments}})
}

impl Projection {
    pub(super) fn tool(&mut self, call: CanonicalToolCall) -> Result<(), GatewayError> {
        let (Some(call_id), Some(name), Some(arguments)) = (&call.id, &call.name, &call.arguments)
        else {
            return Err(failure("dots_output_tool", "Dots 工具调用缺少必要字段。"));
        };
        if self
            .output
            .iter()
            .any(|item| matches!(item, Item::Tool { call: prior, .. } if prior.id == call.id))
        {
            return Err(failure("dots_output_tool", "Dots 工具调用标识重复。"));
        }
        self.reserve(
            escaped_size(call_id)
                .saturating_add(escaped_size(name))
                .saturating_add(
                    call.raw
                        .get("namespace")
                        .and_then(Value::as_str)
                        .map_or(0, escaped_size),
                )
                .saturating_add(escaped_size(arguments)),
        )?;
        let arguments = arguments.clone();
        let (_, _, delta_event, _) = wire(&call);
        let mut chat_call = chat_tool(&call);
        chat_call["index"] = json!(self.tool_count);
        let index = self.add_item(Item::Tool {
            id: format!("fc_{}_{}", self.id, self.output.len()),
            call,
        })?;
        self.tool_count += 1;
        if self.responses {
            self.emit(
                Some(delta_event),
                json!({"output_index":index,"item_id":self.output[index].id(),"delta":arguments}),
            )
        } else {
            self.chat(json!({"tool_calls":[chat_call]}), Value::Null)
        }
    }
}
