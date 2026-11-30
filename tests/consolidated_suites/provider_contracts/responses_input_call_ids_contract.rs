//! Responses `input` items lacking `call_id` must be normalized before strict upstream Serde
//! deserializers (`input[N]: missing field 'call_id'`) and canonical Chat/Messages bridges,
//! while preserving exact raw bytes on clean Codex requests.

use neuro_gateway::protocol::{
    anthropic::pack_anthropic,
    openai::pack_openai,
    responses::{normalize_responses, pack_responses},
};
use neuro_gateway::provider_discovery::{DiscoveredProtocol, ProtocolCapability};
use neuro_gateway::routing::candidate::ProviderAccountPayload;
use neuro_gateway::upstream::openai_compatible_official_api_common::build_request_plan;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
struct StrictUpstreamResponsesRequest {
    input: Vec<StrictInputItemWire>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(dead_code)]
enum StrictInputItemWire {
    Message {
        role: String,
        content: Value,
    },
    Reasoning {
        #[serde(default)]
        summary: Value,
    },
    FunctionCall {
        call_id: String,
        name: String,
        arguments: String,
    },
    FunctionCallOutput {
        call_id: String,
        output: Value,
    },
    CustomToolCall {
        call_id: String,
        name: String,
        input: String,
    },
    CustomToolCallOutput {
        call_id: String,
        output: Value,
    },
    LocalShellCall {
        call_id: String,
        action: Value,
    },
    LocalShellCallOutput {
        id: String,
        output: Value,
    },
}

fn discovered_responses_payload() -> ProviderAccountPayload {
    let mut payload: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter": "openai_compatible",
        "base_url": "https://ds.fixture.invalid/v1",
        "api_key": "synthetic-secret",
        "responses_path": "/responses",
        "request_client_profile": "auto"
    }))
    .unwrap();
    payload.discovered_protocols = vec![ProtocolCapability {
        protocol: DiscoveredProtocol::Responses,
        api_base: "https://ds.fixture.invalid/v1".to_string(),
        verified_models: vec!["deepseek-v4-1-flash-261017".to_string()],
        failed_models: vec![],
    }];
    payload
}

#[test]
fn standalone_codex_function_call_output_at_input_10_deserializes_on_strict_responses_upstream() {
    let mut input = Vec::new();
    for idx in 0..10 {
        input.push(json!({
            "type": "message",
            "role": if idx % 2 == 0 { "user" } else { "assistant" },
            "content": [{"type": if idx % 2 == 0 { "input_text" } else { "output_text" }, "text": format!("turn-{idx}")}]
        }));
    }
    // Exact defect class from Codex CLI / Desktop (#41690 / #42088 / #45914 / #61298):
    // standalone `function_call_output` emitted without `call_id` at `input[10]`.
    input.push(json!({
        "type": "function_call_output",
        "name": "automation_update",
        "output": "Subagent task completed successfully."
    }));
    input.push(json!({
        "type": "message",
        "role": "user",
        "content": [{"type": "input_text", "text": "Continue with DeepSeek."}]
    }));

    let raw = json!({
        "model": "deepseek-v4-1-flash-261017",
        "stream": true,
        "instructions": "Follow instructions.",
        "input": input,
        "store": false,
        "include": ["reasoning.encrypted_content"],
        "parallel_tool_calls": true,
        "prompt_cache_key": "session-fixture"
    });

    // Prove the un-normalized payload triggers the exact Serde `missing field 'call_id'` failure.
    let raw_err = serde_json::from_value::<StrictUpstreamResponsesRequest>(raw.clone())
        .expect_err("raw standalone function_call_output without call_id must fail strict Serde");
    assert!(
        raw_err.to_string().contains("missing field `call_id`"),
        "unexpected serde error: {raw_err}"
    );

    let payload = discovered_responses_payload();
    let req = normalize_responses(raw.clone()).unwrap();
    assert!(
        payload.is_discovered_native(&req),
        "fixture must exercise discovered-native Responses passthrough"
    );
    assert_eq!(
        req.raw_body, raw,
        "normalize_responses must preserve raw_body evidence untouched"
    );

    let planned = build_request_plan(&payload, &req, "deepseek-v4-1-flash-261017", true)
        .unwrap()
        .body
        .unwrap();

    let strict: StrictUpstreamResponsesRequest = serde_json::from_value(planned.clone())
        .expect("normalized RequestPlan body must satisfy strict Serde InputItemWire");
    assert_eq!(strict.input.len(), 12);
    assert_eq!(
        planned["input"][10],
        json!({
            "type": "message",
            "role": "user",
            "content": [{
                "type": "input_text",
                "text": "[automation_update]\nSubagent task completed successfully."
            }]
        })
    );

    // Idempotence and prefix-cache stability across subsequent turns.
    let replay_req = normalize_responses(planned.clone()).unwrap();
    let replayed = build_request_plan(&payload, &replay_req, "deepseek-v4-1-flash-261017", true)
        .unwrap()
        .body
        .unwrap();
    assert_eq!(replayed, planned);
}

#[test]
fn paired_calls_and_local_shell_items_missing_call_id_are_deterministically_paired() {
    let raw = json!({
        "model": "deepseek-v4-1-flash-261017",
        "stream": false,
        "input": [
            {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "run checks"}]},
            {"type": "function_call", "id": "call_from_id", "name": "read_file", "arguments": "{\"path\":\"a.rs\"}"},
            {"type": "function_call_output", "tool_call_id": "call_from_id", "output": "fn main() {}"},
            {"type": "local_shell_call", "status": "completed", "action": {"type": "exec", "command": ["cargo", "check"]}},
            {"type": "local_shell_call_output", "output": "Finished dev profile"},
            {"type": "custom_tool_call", "call_id": "", "name": "apply_patch", "input": "*** Begin Patch"},
            {"type": "custom_tool_call_output", "call_id": null, "output": "Applied"}
        ]
    });

    let payload = discovered_responses_payload();
    let req = normalize_responses(raw).unwrap();
    let planned = build_request_plan(&payload, &req, "deepseek-v4-1-flash-261017", false)
        .unwrap()
        .body
        .unwrap();

    serde_json::from_value::<StrictUpstreamResponsesRequest>(planned.clone())
        .expect("all repaired call/output pairs must deserialize cleanly");

    assert_eq!(planned["input"][1]["call_id"], "call_from_id");
    assert_eq!(planned["input"][2]["call_id"], "call_from_id");
    assert!(planned["input"][2].get("tool_call_id").is_none());

    assert_eq!(planned["input"][3]["call_id"], "call_gw_3");
    assert_eq!(planned["input"][4]["id"], "call_gw_3");

    assert_eq!(planned["input"][5]["call_id"], "call_gw_5");
    assert_eq!(planned["input"][6]["call_id"], "call_gw_5");
}

#[test]
fn canonical_bridges_demote_orphan_outputs_and_pair_repaired_calls() {
    let raw = json!({
        "model": "deepseek-chat",
        "input": [
            {"type": "message", "role": "user", "content": "start"},
            {"type": "function_call_output", "id": "fco_orphan_item", "output": [{"type": "output_text", "text": "companion context"}]},
            {"type": "local_shell_call", "action": {"type": "exec", "command": ["pwd"]}},
            {"type": "local_shell_call_output", "output": "/workspace"}
        ]
    });

    let req = normalize_responses(raw).unwrap();

    let chat = pack_openai(&req, "deepseek-chat", false);
    let msgs = chat["messages"].as_array().unwrap();
    assert_eq!(msgs[0]["role"], "user");
    assert_eq!(msgs[1]["role"], "user");
    assert_eq!(msgs[1]["content"], "companion context");
    assert!(msgs[1].get("tool_call_id").is_none());
    assert_eq!(msgs[2]["role"], "assistant");
    assert_eq!(msgs[2]["tool_calls"][0]["id"], "call_gw_2");
    assert_eq!(msgs[2]["tool_calls"][0]["function"]["name"], "local_shell");
    assert_eq!(msgs[3]["role"], "tool");
    assert_eq!(msgs[3]["tool_call_id"], "call_gw_2");

    let anthropic = pack_anthropic(&req, "claude-sonnet-4-5", false);
    let anth_msgs = anthropic["messages"].as_array().unwrap();
    assert_eq!(anth_msgs[1]["role"], "user");
    assert_eq!(anth_msgs[1]["content"], "companion context");
    assert_eq!(anth_msgs[2]["content"][0]["type"], "tool_use");
    assert_eq!(anth_msgs[2]["content"][0]["id"], "call_gw_2");
    assert_eq!(anth_msgs[3]["content"][0]["type"], "tool_result");
    assert_eq!(anth_msgs[3]["content"][0]["tool_use_id"], "call_gw_2");

    let repacked = pack_responses(&req, "deepseek-chat", false);
    assert_eq!(repacked["input"][1]["role"], "user");
    assert_eq!(repacked["input"][2]["call_id"], "call_gw_2");
    assert_eq!(repacked["input"][3]["call_id"], "call_gw_2");
}

#[test]
fn local_shell_wire_id_and_computer_screenshot_survive_native_replay() {
    let shell = json!({"type":"local_shell_call_output","id":"call_shell","output":"ok"});
    let screenshot = json!({"type":"computer_screenshot","file_id":"file_image"});
    let raw = json!({"model":"m","input":[
        {"type":"local_shell_call","id":"lsh_item","call_id":"call_shell","status":"completed","action":{"type":"exec","command":["pwd"]}},
        shell,
        {"type":"computer_call","call_id":"call_screen"},
        {"type":"computer_call_output","id":"cuo_item","output":screenshot,"acknowledged_safety_checks":[]}
    ]});
    let req = normalize_responses(raw.clone()).unwrap();
    assert_eq!(req.messages[1].tool_call_id.as_deref(), Some("call_shell"));
    let planned = build_request_plan(&discovered_responses_payload(), &req, "m", false)
        .unwrap()
        .body
        .unwrap();
    assert_eq!(planned["input"][1], shell);
    let mut expected = raw["input"][3].clone();
    expected["call_id"] = json!("call_screen");
    assert_eq!(planned["input"][3], expected);
    let mut chat_only = discovered_responses_payload();
    chat_only.discovered_protocols.clear();
    chat_only.responses_path = None;
    chat_only.chat_completions_path = Some("/chat/completions".into());
    assert!(build_request_plan(&chat_only, &req, "m", false).is_err());
}

#[test]
fn explicit_and_implicit_repairs_respect_turn_order_unique_ownership_and_type() {
    let call = json!({"type":"function_call","name":"read","call_id":"call_A","arguments":"{}"});
    let alias = json!({"type":"function_call_output","tool_call_id":"call_A","output":"one"});
    let other = json!({"type":"function_call","name":"read","call_id":"call_B","arguments":"{}"});
    for input in [
        json!([alias, call]),
        json!([call, {"role":"user","content":"new turn"}, alias]),
        json!([call, alias, alias]),
        json!([call, {"type":"custom_tool_call_output","tool_call_id":"call_A","output":"one"}]),
        json!([call, other, {"type":"function_call_output","output":"ambiguous"}]),
    ] {
        assert!(
            normalize_responses(json!({"input":input})).is_err(),
            "{input}"
        );
    }
    let req = normalize_responses(json!({"input":[call, other,
        {"type":"function_call_output","output":"B"},
        alias
    ]}))
    .unwrap();
    assert_eq!(req.messages[2].tool_call_id.as_deref(), Some("call_B"));
    assert_eq!(req.messages[3].tool_call_id.as_deref(), Some("call_A"));
}
