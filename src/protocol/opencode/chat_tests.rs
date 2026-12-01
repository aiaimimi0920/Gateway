//! Native preservation must never undo canonical policy changes.
use super::*;
use serde_json::json;

#[test]
fn opencode_chat_preserves_native_messages_until_canonical_policy_changes_them() {
    let preset = crate::preset::get_builtin_preset(FREE_PRESET).unwrap();
    let overrides = serde_json::from_value(json!({"base_url":METERED_BASE,"api_key":""})).unwrap();
    let account = crate::preset::compile_provider_account(&preset, &overrides);
    let raw = json!({"model":"big-pickle","stream":true,"messages":[
        {"role":"developer","content":[{"type":"text","text":"original policy","cache_control":{"type":"ephemeral"}}]},
        {"role":"system","content":"second policy"},
        {"role":"user","content":"hi"}
    ]});
    let mut req = openai::normalize_chat_completions(raw.clone()).unwrap();
    assert_eq!(
        req.messages[0].role,
        crate::protocol::canonical::MessageRole::System
    );
    let original = plan(&account, &req, "big-pickle", true).unwrap();
    assert_eq!(original.body.unwrap()["messages"], raw["messages"]);

    let replacement = openai::normalize_chat_completions(json!({"messages":[
        {"role":"system","content":"policy replacement"},
        {"role":"system","content":"second replacement"},
        {"role":"user","content":"filtered"}
    ]}))
    .unwrap();
    req.messages = replacement.messages;
    let changed = plan(&account, &req, "big-pickle", true)
        .unwrap()
        .body
        .unwrap();
    assert_eq!(changed["messages"].as_array().unwrap().len(), 3);
    assert_eq!(changed["messages"][0]["content"], "policy replacement");
    assert_eq!(changed["messages"][1]["content"], "second replacement");
    assert_eq!(changed["messages"][2]["content"], "filtered");
    assert!(!changed.to_string().contains("original policy"));
}
