use super::*;
use serde_json::json;

fn renamed() -> ToolRenames {
    let mut table = ToolRenames::default();
    table.add("lookup_weather");
    table.add("mcp__github__create_issue");
    table
}

#[test]
fn alias_uses_mcp_prefix_and_twelve_hex() {
    let alias = alias_for("lookup_weather");
    assert!(alias.starts_with("mcp_"), "{alias}");
    let hex = &alias["mcp_".len()..];
    assert_eq!(hex.len(), 12);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(is_alias_shaped(&alias));
    assert!(is_alias_shaped(&format!("{alias}_2")));
    assert!(!is_alias_shaped("clnt_01234567"));
    assert!(!is_alias_shaped("mcp_0123"));
}

#[test]
fn add_is_idempotent_and_resolvable() {
    let mut table = ToolRenames::default();
    let alias = table.add("lookup_weather");
    assert_eq!(table.add("lookup_weather"), alias);
    assert_eq!(table.resolve(&alias), Some("lookup_weather"));
    assert_eq!(table.resolve("mcp_unknown"), None);
    assert_eq!(table.len(), 1);
}

#[test]
fn alias_collisions_stay_reversible() {
    let mut table = ToolRenames::default();
    let base = alias_for("lookup_weather");
    table.pairs.push((base.clone(), "lookup_weather".into()));
    let second = table.add("other_tool");
    assert_ne!(second, base);
    assert_eq!(table.resolve(&second), Some("other_tool"));
    assert_eq!(table.resolve(&base), Some("lookup_weather"));
}

#[test]
fn chat_tool_calls_restore_only_protocol_positions() {
    let table = renamed();
    let weather = "lookup_weather";
    let mut frame = json!({
        "choices": [{
            "delta": {
                "content": "use mcp_aaaaaaaaaaaa please",
                "tool_calls": [{
                    "index": 0,
                    "id": "call_1",
                    "type": "function",
                    "function": { "name": alias_for("lookup_weather"), "arguments": "{}" }
                }]
            },
            "message": { "function_call": { "name": alias_for("lookup_weather"), "arguments": "{}" } }
        }]
    });
    assert!(restore_json(Wire::Chat, &table, &mut frame));
    assert_eq!(
        frame["choices"][0]["delta"]["tool_calls"][0]["function"]["name"],
        json!(weather)
    );
    assert_eq!(
        frame["choices"][0]["message"]["function_call"]["name"],
        json!(weather)
    );
    assert_eq!(
        frame["choices"][0]["delta"]["content"],
        json!("use mcp_aaaaaaaaaaaa please")
    );
}

#[test]
fn responses_restores_function_and_custom_tool_calls() {
    let table = renamed();
    let github = alias_for("mcp__github__create_issue");
    let mut frame = json!({
        "type": "response.output_item.added",
        "output": [
            { "type": "function_call", "name": github, "call_id": "c1" },
            { "type": "custom_tool_call", "name": github, "call_id": "c2" },
            { "type": "message", "content": [{ "type": "output_text", "text": github }] }
        ]
    });
    assert!(restore_json(Wire::Responses, &table, &mut frame));
    assert_eq!(
        frame["output"][0]["name"],
        json!("mcp__github__create_issue")
    );
    assert_eq!(
        frame["output"][1]["name"],
        json!("mcp__github__create_issue")
    );
    assert_eq!(frame["output"][2]["content"][0]["text"], json!(github));
}

#[test]
fn messages_restores_tool_use_blocks_only() {
    let table = renamed();
    let weather = "lookup_weather";
    let mut frame = json!({
        "type": "message_start",
        "message": {
            "role": "assistant",
            "content": [{ "type": "tool_use", "id": "toolu_1", "name": alias_for(weather), "input": {} }]
        }
    });
    assert!(restore_json(Wire::Messages, &table, &mut frame));
    assert_eq!(
        frame["message"]["content"][0]["name"],
        json!("lookup_weather")
    );
}

#[test]
fn absent_alias_leaves_frame_untouched() {
    let table = renamed();
    let original = json!({
        "choices": [{ "delta": { "tool_calls": [{ "function": { "name": "edit" } }] } }]
    });
    let mut frame = original.clone();
    assert!(!restore_json(Wire::Chat, &table, &mut frame));
    assert_eq!(frame, original);
}

#[test]
fn fast_path_detects_tool_frames() {
    assert!(may_carry_tool_name(br#"data: {"tool_calls":[]}"#));
    assert!(may_carry_tool_name(br#"{"type":"custom_tool_call"}"#));
    assert!(!may_carry_tool_name(br#"data: {"content":"hello"}"#));
}
