use super::*;
use serde_json::{json, Value};

const BASE: &str = "https://api.cline.bot/api/v1";
const MODEL: &str = "openai/gpt-5";

fn outgoing(req: &CanonicalRelayRequest, base: &str) -> Value {
    let mut account = make_payload(base);
    account.chat_completions_path = Some("/chat/completions".into());
    let plan = build_request_plan(&account, req, MODEL, true).unwrap();
    assert_eq!(plan.url, format!("{base}/chat/completions"));
    plan.body.unwrap()
}

#[test]
fn cline_sdk_and_equivalent_responses_match_complete_chat_json() {
    let direct: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/cline/chat-language.json"
    ))
    .unwrap();
    let native = openai::normalize_chat_completions(direct.clone()).unwrap();
    assert_eq!(outgoing(&native, BASE), direct);
    let codex = responses::normalize_responses(json!({
        "instructions":"Be brief.", "model":MODEL, "stream":true, "store":false,
        "include":["reasoning.encrypted_content"], "reasoning":{"effort":"high","summary":"auto"},
        "max_output_tokens":512, "input":[{"role":"user","content":"Read alpha"},
        {"type":"reasoning","summary":[]},
        {"type":"function_call","call_id":"call_1","name":"read","arguments":"{\"path\":\"alpha\"}"},
        {"type":"function_call_output","call_id":"call_1","output":"ok"}],
        "tools":[{"type":"function","name":"read","description":"Read","parameters":{"type":"object","properties":{"path":{"type":"string"}}}}]
    })).unwrap();
    assert_eq!(outgoing(&codex, BASE), direct);
    let ordinary = outgoing(&codex, "https://example.invalid/v1");
    assert!(ordinary.get("reasoning_effort").is_none());
}

#[test]
fn cline_keeps_all_instruction_turns_and_policy_edits() {
    let mut req = responses::normalize_responses(json!({
        "instructions":"first", "input":[{"role":"developer","content":"second"},{"role":"user","content":"hello"}]
    })).unwrap();
    req.messages.last_mut().unwrap().content = vec![ContentPart::Text {
        text: "edited".into(),
    }];
    assert_eq!(
        outgoing(&req, BASE)["messages"],
        json!([
            {"role":"system","content":"first"}, {"role":"system","content":"second"},
            {"role":"user","content":"edited"}
        ])
    );
}

#[test]
fn cline_native_history_is_lossless_but_never_replayed_over_edits() {
    let msg = json!({"role":"assistant","content":null,"reasoning_details":[{"data":"opaque"}],
        "tool_calls":[{"type":"function","id":"a","function":{"name":"read","arguments":"{\"path\":\"a&amp;b\"}"}}]});
    let mut req = openai::normalize_chat_completions(json!({"messages":[msg]})).unwrap();
    assert_eq!(outgoing(&req, BASE)["messages"][0], msg);
    req.messages[0].tool_calls[0].arguments = Some("{}".into());
    let edited = &outgoing(&req, BASE)["messages"][0];
    assert_eq!(edited["tool_calls"][0]["function"]["arguments"], "{}");
    assert!(edited.get("reasoning_details").is_none());
}

/// Only consume the isolated, synthetic outputs of tools/capture-cline-cli-inputs.mjs.
#[test]
#[ignore = "set GATEWAY_CLINE_CLI_CAPTURES to the local capture directory"]
fn cline_actual_cli_captures_reach_the_request_planner() {
    let root = std::path::PathBuf::from(std::env::var_os("GATEWAY_CLINE_CLI_CAPTURES").unwrap());
    for name in ["cline-native", "cline", "codex"] {
        let raw: Value = serde_json::from_reader(
            std::fs::File::open(root.join(format!("{name}.json"))).unwrap(),
        )
        .unwrap();
        let req = if name == "codex" {
            responses::normalize_responses(raw.clone()).unwrap()
        } else {
            openai::normalize_chat_completions(raw.clone()).unwrap()
        };
        let wire = outgoing(&req, BASE);
        if name != "codex" {
            // Do not print captured prompts in diagnostics.
            assert!(
                wire == raw,
                "{name}: planner changed the captured native Chat JSON"
            );
        } else {
            assert_eq!(wire["model"], raw["model"]);
            assert_eq!(
                wire["tools"].as_array().unwrap().len(),
                raw["tools"].as_array().unwrap().len()
            );
            assert!(wire["messages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["role"] == "user"
                    && m["content"].to_string().contains("Reply with ALPHA only.")));
            assert!(wire.get("input").is_none() && wire.get("store").is_none());
        }
    }
}
