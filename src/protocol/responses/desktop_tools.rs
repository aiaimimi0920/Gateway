//! Inline native tool declarations are not top-level functions or ordinary messages.
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind};

pub(crate) fn has_desktop_tool_envelope(req: &CanonicalRelayRequest) -> bool {
    req.endpoint_kind == EndpointKind::Responses && has_desktop_items(&req.raw_body)
}

pub(super) fn has_desktop_items(body: &serde_json::Value) -> bool {
    body["input"].as_array().is_some_and(|items| {
        items.iter().any(|item| {
            matches!(
                item["type"].as_str(),
                Some("additional_tools" | "custom_tool_call" | "custom_tool_call_output")
            ) || (item["type"] == "function_call" && item.get("namespace").is_some())
                || (item["name"] == "goal_objective" && is_codex_standalone_context(item))
        })
    }) || body["tools"].as_array().is_some_and(|tools| {
        tools
            .iter()
            .any(|tool| matches!(tool["type"].as_str(), Some("namespace" | "custom")))
    })
}

/// Desktop can inject context that looks like a function result but has no call.
/// This is a shape check, not proof of sender identity or authority.
pub(crate) fn is_codex_standalone_context(item: &serde_json::Value) -> bool {
    if item["type"] != "function_call_output" {
        return false;
    }
    let Some(fields) = item.as_object() else {
        return false;
    };
    let Some(id) = item["id"].as_str().and_then(|s| s.strip_prefix("fco_")) else {
        return false;
    };
    let Some(output) = item["output"].as_str() else {
        return false;
    };
    match (item["namespace"].as_str(), item["name"].as_str()) {
        (Some("agent"), Some(name @ ("goal_objective" | "browser_tabs" | "automation_run"))) => {
            !output.is_empty()
                // Older goal records also accept compact UUIDs. Tab snapshots use fco_<hyphenated UUID>.
                && (name == "goal_objective" || id.len() == 36)
                && uuid::Uuid::parse_str(id).is_ok()
                && ((fields.len() == 5 && name != "automation_run")
                    || (fields.len() == 6
                        && fields
                            .get("internal_chat_message_metadata_passthrough")
                            .is_some_and(agent_turn_metadata)))
        }
        (Some("codex_app"), Some("send_message_to_thread")) => {
            fields.len() == 5
                && id.len() == 36
                && uuid::Uuid::parse_str(id).is_ok()
                && delegation(output)
        }
        _ => false,
    }
}

// Only the observed turn annotation is allowed. Neither field is a tool link
// or a trusted source of session identity. Preserve both on the native wire.
fn agent_turn_metadata(value: &serde_json::Value) -> bool {
    value.as_object().is_some_and(|fields| fields.len() == 2)
        && value["turn_id"]
            .as_str()
            .is_some_and(|id| id.len() == 36 && uuid::Uuid::parse_str(id).is_ok())
        && value["create_time"]
            .as_f64()
            .is_some_and(|t| t.is_finite() && t >= 0.0)
}

fn delegation(output: &str) -> bool {
    if output.len() > 1024 * 1024 {
        return false;
    }
    let Some((source, rest)) = output
        .trim()
        .strip_prefix("<codex_delegation>")
        .and_then(|s| s.trim_start().strip_prefix("<source_thread_id>"))
        .and_then(|s| s.split_once("</source_thread_id>"))
    else {
        return false;
    };
    source.len() == 36
        && uuid::Uuid::parse_str(source).is_ok()
        && rest
            .trim_start()
            .strip_prefix("<input>")
            .and_then(|s| s.split_once("</input>"))
            .is_some_and(|(text, end)| {
                !text.trim().is_empty() && end.trim() == "</codex_delegation>"
            })
}

#[cfg(test)]
pub(crate) fn delegation_fixture() -> serde_json::Value {
    serde_json::json!({
        "type":"function_call_output", "id":"fco_00000000-0000-4000-8000-000000000002",
        "namespace":"codex_app", "name":"send_message_to_thread",
        "output":concat!(
            "<codex_delegation>\n  <source_thread_id>00000000-0000-4000-8000-000000000003</source_thread_id>\n",
            "  <input>第一行\n第二行，保留原文。</input>\n</codex_delegation>"
        )
    })
}

#[cfg(test)]
pub(crate) fn desktop_tools_fixture(model: &str, stream: bool) -> serde_json::Value {
    // Wire structure from the installed Desktop app-server capture; content is synthetic.
    serde_json::json!({
        "model": model,
        "input": [
            {"type":"additional_tools","role":"developer","id":"tools_fixture",
             "tools":[{"type":"namespace","name":"fixture","tools":[
                 {"type":"function","name":"fixture_function","parameters":{"type":"object"}}
             ]}]},
            {"type":"message","role":"developer","id":"msg_instructions",
             "content":[{"type":"input_text","text":"Local fixture"}]},
            {"type":"message","role":"user","id":"msg_question",
             "content":[{"type":"input_text","text":"法国的首都在哪里？"}]}
        ],
        "stream": stream,
        "store": false,
        "tool_choice": "auto",
        "parallel_tool_calls": false,
        "include": ["reasoning.encrypted_content"],
        "reasoning": {"effort":"low","context":"all_turns"},
        "text": {"verbosity":"medium"},
        "prompt_cache_key": "fixture",
        "client_metadata": {"thread_id":"fixture","turn_id":"fixture"}
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn browser_tabs_is_a_turn_boundary_even_during_other_call_repairs() {
        let tabs = json!({
            "type":"function_call_output", "id":"fco_00000000-0000-4000-8000-000000000003",
            "namespace":"agent", "name":"browser_tabs", "output":"Fixture preview"
        });
        for (key, value) in [
            ("id", json!("fco_00000000000040008000000000000003")),
            ("namespace", json!("other")),
            ("name", json!("browser_tabs_other")),
            ("output", json!("")),
            ("output", json!([])),
            ("call_id", json!("old")),
            ("tool_call_id", json!("old")),
        ] {
            let mut other = tabs.clone();
            other[key] = value;
            assert!(!is_codex_standalone_context(&other), "{key}");
        }
        let mut body = json!({"input":[
            {"type":"function_call","name":"browser_tabs","call_id":"old","arguments":"{}"},
            tabs,
            {"type":"function_call","name":"read","call_id":"new","arguments":"{}"},
            {"type":"function_call_output","name":"read","output":"result"},
            {"type":"compaction_trigger"}
        ]});
        crate::protocol::responses::normalize_input_call_ids(&mut body).unwrap();
        assert_eq!(body["input"][1], tabs);
        assert_eq!(body["input"][3]["call_id"], "new");
    }

    #[test]
    fn custom_tools_and_history_require_lossless_responses_routes() {
        for body in [
            json!({"model":"fixture","input":"hello","tools":[{"type":"custom","name":"patch"}]}),
            json!({"model":"fixture","input":[{"type":"custom_tool_call","call_id":"c","name":"patch","input":"raw"}]}),
            json!({"model":"fixture","input":[{"type":"custom_tool_call_output","call_id":"c","output":"ok"}]}),
        ] {
            let request = crate::protocol::responses::normalize_responses(body).unwrap();
            assert!(has_desktop_tool_envelope(&request));
        }
        let ordinary = crate::protocol::responses::normalize_responses(json!({
            "model":"fixture","input":"hello","tools":[
                {"type":"function","name":"lookup","parameters":{"type":"object"}}
            ]
        }))
        .unwrap();
        assert!(!has_desktop_tool_envelope(&ordinary));
    }
}
