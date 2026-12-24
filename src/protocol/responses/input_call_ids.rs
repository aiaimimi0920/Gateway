//! Repair missing `call_id` fields in Responses `input` history without touching valid wire items.
//!
//! Local shell outputs link via `id`; other supported tool outputs link via `call_id`.
//! Clean inputs stay untouched so native transports can reuse their original bytes.

use super::desktop_tools::{has_desktop_items, is_codex_standalone_context};
use crate::error::GatewayError;
use serde_json::{json, Value};
use std::borrow::Cow;
mod pairing;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ToolFamily {
    Function,
    Custom,
    LocalShell,
    Computer,
}

impl ToolFamily {
    fn from_call_type(kind: &str) -> Option<Self> {
        match kind {
            "function_call" => Some(Self::Function),
            "custom_tool_call" => Some(Self::Custom),
            "local_shell_call" => Some(Self::LocalShell),
            "computer_call" => Some(Self::Computer),
            _ => None,
        }
    }

    fn from_output_type(kind: &str) -> Option<Self> {
        match kind {
            "function_call_output" => Some(Self::Function),
            "custom_tool_call_output" => Some(Self::Custom),
            "local_shell_call_output" => Some(Self::LocalShell),
            "computer_call_output" => Some(Self::Computer),
            _ => None,
        }
    }

    fn matches_output(self, output: Self) -> bool {
        self == output || (self == Self::LocalShell && output == Self::Function)
    }

    fn output_key(self) -> &'static str {
        if self == Self::LocalShell {
            "id"
        } else {
            "call_id"
        }
    }
}

fn nonempty_str<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
}

fn item_needs_call_id_repair(item: &Value) -> bool {
    let Some(kind) = item.get("type").and_then(Value::as_str) else {
        return false;
    };
    if let Some(family) = ToolFamily::from_output_type(kind) {
        nonempty_str(item, family.output_key()).is_none()
    } else {
        ToolFamily::from_call_type(kind).is_some() && nonempty_str(item, "call_id").is_none()
    }
}

fn array_needs_call_id_repair(items: &[Value]) -> bool {
    items.iter().any(item_needs_call_id_repair)
}

fn remote_history(body: &Value) -> bool {
    nonempty_str(body, "previous_response_id").is_some()
        || nonempty_str(body, "conversation").is_some()
        || body
            .get("conversation")
            .and_then(|v| nonempty_str(v, "id"))
            .is_some()
}

pub(super) fn canonical_input<'a>(
    body: &Value,
    items: &'a [Value],
) -> Result<Cow<'a, [Value]>, GatewayError> {
    if !array_needs_call_id_repair(items) {
        return Ok(Cow::Borrowed(items));
    }
    let mut repaired = items.to_vec();
    project_context(&mut repaired);
    pairing::repair(&mut repaired, remote_history(body))?;
    Ok(Cow::Owned(repaired))
}

fn project_context(items: &mut [Value]) {
    for item in items {
        if is_codex_standalone_context(item) {
            *item = json!({
                "type": "message", "role": "user",
                "content": standalone_output_to_message_content(item)
            });
        }
    }
}

fn is_non_assistant_turn_boundary(item: &Value) -> bool {
    // Native desktop replay retains the original record, but pairing must see
    // the same user boundary as the canonical view, even beside a same-name call.
    if is_codex_standalone_context(item) {
        return true;
    }
    let is_message = match item.get("type").and_then(Value::as_str) {
        Some("message") => true,
        None => item.get("role").and_then(Value::as_str).is_some(),
        _ => false,
    };
    is_message
        && item
            .get("role")
            .and_then(Value::as_str)
            .is_some_and(|role| role != "assistant")
}

fn prefix_name(name: Option<&str>, text: &str) -> String {
    match name {
        Some(n) if text.is_empty() => format!("[{n}]"),
        Some(n) => format!("[{n}]\n{text}"),
        None => text.to_owned(),
    }
}

fn standalone_output_to_message_content(item: &Value) -> Vec<Value> {
    let name = nonempty_str(item, "name");
    match item.get("output") {
        None | Some(Value::Null) => {
            vec![json!({"type": "input_text", "text": prefix_name(name, "")})]
        }
        Some(Value::String(text)) => {
            vec![json!({"type": "input_text", "text": prefix_name(name, text)})]
        }
        Some(Value::Array(parts)) => {
            let mut content = Vec::with_capacity(parts.len().max(1));
            for part in parts {
                match part.get("type").and_then(Value::as_str) {
                    Some("input_text" | "output_text" | "text")
                        if part.get("text").is_some_and(Value::is_string) =>
                    {
                        content.push(json!({
                            "type": "input_text",
                            "text": part["text"].as_str().unwrap_or_default(),
                        }));
                    }
                    Some("input_image" | "input_file") => {
                        content.push(part.clone());
                    }
                    _ => {
                        content.push(json!({
                            "type": "input_text",
                            "text": super::normalize_arguments_value(part),
                        }));
                    }
                }
            }
            if content.is_empty() {
                content.push(json!({"type": "input_text", "text": prefix_name(name, "")}));
            } else if let Some(n) = name {
                if content[0].get("type").and_then(Value::as_str) == Some("input_text") {
                    let existing = content[0]["text"].as_str().unwrap_or_default();
                    content[0]["text"] = Value::String(prefix_name(Some(n), existing));
                } else {
                    content.insert(0, json!({"type": "input_text", "text": format!("[{n}]")}));
                }
            }
            content
        }
        Some(other) => vec![json!({
            "type": "input_text",
            "text": prefix_name(name, &super::normalize_arguments_value(other)),
        })],
    }
}

pub(crate) fn normalize_input_call_ids(body: &mut Value) -> Result<(), GatewayError> {
    normalize_wire_call_ids(body, false)
}

pub(super) fn normalize_wire_call_ids(body: &mut Value, compact: bool) -> Result<(), GatewayError> {
    let Some(items) = body["input"].as_array() else {
        return Ok(());
    };
    if !array_needs_call_id_repair(items) {
        return Ok(());
    }
    // Compact can omit the desktop tool declarations. A recognized standalone
    // context is still a turn boundary, not a missing tool link or a new message.
    let preserve_context = compact
        || has_desktop_items(body)
        || super::NativeModes::from_body(body).is_some()
        || items.iter().any(|item| {
            matches!(
                item["type"].as_str(),
                Some("compaction" | "compaction_trigger")
            )
        });
    if preserve_context
        && !items
            .iter()
            .any(|item| item_needs_call_id_repair(item) && !is_codex_standalone_context(item))
    {
        return Ok(());
    }
    let remote = remote_history(body);
    let items = body["input"].as_array_mut().expect("checked input array");
    if !preserve_context {
        project_context(items);
    }
    pairing::repair(items, remote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_requests_are_untouched() {
        let mut body = json!({
            "input": [
                {"type": "message", "role": "user", "content": "hi"},
                {"type": "function_call", "call_id": "call_1", "name": "fn", "arguments": "{}"},
                {"type": "function_call_output", "call_id": "call_1", "output": "ok"}
            ]
        });
        let expected = body.clone();
        normalize_input_call_ids(&mut body).unwrap();
        assert_eq!(body, expected);
    }

    #[test]
    fn desktop_context_is_not_a_link_even_in_history_needing_other_repairs() {
        let note = crate::protocol::responses::delegation_fixture();
        let mut body = json!({"input":[
            {"type":"function_call","name":"send_message_to_thread","call_id":"old","arguments":"{}"},
            note,
            {"type":"function_call","name":"read","arguments":"{}"},
            {"type":"function_call_output","name":"read","output":"value"}
        ]});
        let mut native = body.clone();
        native["tools"] = json!([{"type":"namespace","name":"probe","tools":[]}]);
        normalize_input_call_ids(&mut native).unwrap();
        assert_eq!(native["input"][1], note);
        normalize_input_call_ids(&mut body).unwrap();
        assert_eq!(body["input"][1]["role"], "user");
        assert!(body["input"][1].get("call_id").is_none());
        for wire in [native, body] {
            assert_eq!(wire["input"][0]["call_id"], "old");
            assert_eq!(wire["input"][2]["call_id"], "call_gw_2");
            assert_eq!(wire["input"][3]["call_id"], "call_gw_2");
        }
    }

    #[test]
    fn remote_history_retains_alias_call_id_and_standalone_preserves_images() {
        let mut remote = json!({
            "previous_response_id": "resp_prev",
            "input": [
                {"type": "function_call_output", "tool_call_id": "call_remote", "output": "done"}
            ]
        });
        normalize_input_call_ids(&mut remote).unwrap();
        assert_eq!(remote["input"][0]["call_id"], "call_remote");
        assert!(remote["input"][0].get("tool_call_id").is_none());

        let image = json!({"type": "input_image", "image_url": "data:image/png;base64,aW1hZ2U="});
        let mut standalone = json!({
            "input": [
                {"type": "function_call", "call_id": "call_gw_1", "name": "taken", "arguments": "{}"},
                {"type": "function_call", "name": "collide", "arguments": "{}"},
                {"type": "function_call_output", "name": "collide", "output": "paired"},
                {"type": "function_call_output", "name": "codex_apps_open_page", "output": [image.clone()]}
            ]
        });
        normalize_input_call_ids(&mut standalone).unwrap();
        assert_eq!(standalone["input"][1]["call_id"], "call_gw_1_1");
        assert_eq!(standalone["input"][2]["call_id"], "call_gw_1_1");
        assert_eq!(standalone["input"][3]["type"], "message");
        assert_eq!(standalone["input"][3]["role"], "user");
        assert_eq!(
            standalone["input"][3]["content"][0]["text"],
            "[codex_apps_open_page]"
        );
        assert_eq!(standalone["input"][3]["content"][1], image);
    }

    #[test]
    fn recover_missing_call_from_authoritative_output_without_rewriting_it() {
        let output = json!({"type":"function_call_output","id":"fco_item","call_id":" call_A ","output":"ok"});
        let mut body = json!({"input":[
            {"type":"function_call","id":"fc_item","name":"read","arguments":"{}"}, output
        ]});
        normalize_input_call_ids(&mut body).unwrap();
        assert_eq!(body["input"][0]["call_id"], " call_A ");
        assert_eq!(body["input"][1], output);
    }

    #[test]
    fn never_invent_a_remote_reference_from_an_output_item_id() {
        let mut body = json!({"conversation":{"id":"conv_1"},"input":[
            {"type":"function_call","name":"local"},
            {"type":"function_call_output","tool_call_id":"call_gw_0","output":"remote"},
            {"type":"function_call_output","output":"local"}
        ]});
        normalize_input_call_ids(&mut body).unwrap();
        assert_eq!(body["input"][0]["call_id"], "call_gw_0_1");
        assert_eq!(body["input"][1]["call_id"], "call_gw_0");
        assert_eq!(body["input"][2]["call_id"], "call_gw_0_1");
        let mut screenshot = json!({"previous_response_id":"resp_1","input":[
            {"type":"computer_call_output","id":"cuo_item","output":{"type":"computer_screenshot","file_id":"file_1"}}
        ]});
        assert!(normalize_input_call_ids(&mut screenshot).is_err());
        for invalid_history in [json!(false), json!([]), json!(" "), json!({})] {
            let mut request = json!({"conversation":invalid_history,"input":[
                {"type":"function_call_output","tool_call_id":"call_remote","output":"remote"}
            ]});
            assert!(normalize_input_call_ids(&mut request).is_err());
        }
    }

    #[test]
    fn colliding_or_ambiguous_aliases_cannot_manufacture_a_pair() {
        for input in [
            json!([{"type":"function_call","call_id":"a"},{"type":"function_call","tool_call_id":"a"}]),
            json!([{"type":"function_call_output","call_id":"a","output":"?"},{"type":"function_call","tool_call_id":"a"}]),
            json!([{"type":"function_call","tool_call_id":"a"},{"type":"custom_tool_call_output","call_id":"a","output":"?"}]),
            json!([{"type":"function_call","id":"fc_item","call_id":"a"},
                {"type":"function_call","id":"fc_item","call_id":"b"},
                {"type":"function_call_output","tool_call_id":"fc_item","output":"?"}]),
            json!([{"type":"function_call","name":"read","call_id":"a"},
                {"type":"function_call_output","tool_call_id":"a","name":"write","output":"?"}]),
        ] {
            assert!(normalize_input_call_ids(&mut json!({"input":input})).is_err());
        }
    }
}
