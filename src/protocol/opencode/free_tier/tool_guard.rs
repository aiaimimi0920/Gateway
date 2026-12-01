//! Tool continuation frames must reference a previously authorized function call.
use super::aliases::{ToolRenames, Wire};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct ToolGuard {
    chat: HashMap<(u64, Option<u64>), ChatCall>,
    pending: usize,
    responses: HashMap<String, String>,
}

#[derive(Default)]
struct ChatCall {
    name: String,
    authorized: bool,
}

impl ToolGuard {
    pub(super) fn pending(&self) -> bool {
        self.pending != 0
    }

    /// Return whether name fragments were rewritten, including a removed incomplete name.
    pub(super) fn validate(
        &mut self,
        wire: Wire,
        table: &ToolRenames,
        value: &mut Value,
    ) -> Result<bool, ()> {
        match wire {
            Wire::Chat => self.chat(table, value),
            Wire::Responses => self.responses(table, value).map(|()| false),
            // Native Messages guard checks block indices and deltas; aliases checks the start name.
            Wire::Messages => Ok(false),
        }
    }

    fn chat(&mut self, table: &ToolRenames, value: &mut Value) -> Result<bool, ()> {
        let mut changed = false;
        for choice in value
            .get_mut("choices")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let index = choice["index"].as_u64();
            for slot in ["message", "delta"] {
                let Some(carrier) = choice.get_mut(slot) else {
                    continue;
                };
                for call in carrier
                    .get_mut("tool_calls")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    if call.get("type").is_some_and(|kind| kind != "function") {
                        return Err(());
                    }
                    let key = (index.ok_or(())?, Some(call["index"].as_u64().ok_or(())?));
                    changed |= self.function(key, table, call.get_mut("function"))?;
                }
                if let Some(function) = carrier.get_mut("function_call").filter(|v| !v.is_null()) {
                    changed |= self.function((index.ok_or(())?, None), table, Some(function))?;
                }
            }
            if !choice["finish_reason"].is_null()
                && self.chat.iter().any(|((choice_index, _), call)| {
                    Some(*choice_index) == index && !call.authorized
                })
            {
                return Err(());
            }
        }
        Ok(changed)
    }

    fn function(
        &mut self,
        key: (u64, Option<u64>),
        table: &ToolRenames,
        function: Option<&mut Value>,
    ) -> Result<bool, ()> {
        if table.is_empty() {
            return Err(());
        }
        if !self.chat.contains_key(&key) {
            if self.chat.len() >= 4096 {
                return Err(());
            }
            self.chat.insert(key, ChatCall::default());
            self.pending += 1;
        }
        let call = self.chat.get_mut(&key).unwrap();
        let Some(function) = function else {
            return Ok(false);
        };
        let function = function.as_object_mut().ok_or(())?;
        let Some(name) = function.get("name") else {
            return Ok(false);
        };
        let name = name.as_str().ok_or(())?.to_owned();
        if call.authorized {
            if !name.is_empty() && name != call.name {
                return Err(());
            }
            if name.is_empty() {
                function.remove("name");
                return Ok(true);
            }
            return Ok(false);
        }
        call.name.push_str(&name);
        if !table.has_prefix(&call.name) {
            return Err(());
        }
        if table.resolve(&call.name).is_some() {
            call.authorized = true;
            self.pending -= 1;
            function.insert("name".into(), Value::String(call.name.clone()));
        } else {
            function.remove("name");
        }
        Ok(true)
    }

    fn responses(&mut self, table: &ToolRenames, value: &Value) -> Result<(), ()> {
        let kind = value["type"].as_str().unwrap_or_default();
        if kind.starts_with("response.custom_tool_call_input.") {
            return Err(());
        }
        if kind.starts_with("response.function_call_arguments.") {
            let id = value["item_id"].as_str().ok_or(())?;
            if !self.responses.contains_key(id) {
                return Err(());
            }
        }
        if matches!(
            kind,
            "response.output_item.added" | "response.output_item.done"
        ) && value["item"]["type"] == "function_call"
        {
            let item = &value["item"];
            let id = item["id"]
                .as_str()
                .filter(|id| !id.is_empty() && id.len() <= 1024)
                .ok_or(())?;
            let name = item["name"]
                .as_str()
                .filter(|name| table.resolve(name).is_some())
                .ok_or(())?;
            if self
                .responses
                .get(id)
                .is_some_and(|previous| previous != name)
            {
                return Err(());
            }
            if !self.responses.contains_key(id) && self.responses.len() >= 4096 {
                return Err(());
            }
            self.responses.insert(id.into(), name.into());
        }
        Ok(())
    }
}
