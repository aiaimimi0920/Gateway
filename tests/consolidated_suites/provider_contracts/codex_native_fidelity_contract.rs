//! Regressions obtained from real Codex exec/TUI captures, using synthetic data only.
use neuro_gateway::{
    protocol::responses::normalize_responses,
    routing::candidate::ProviderAccountPayload,
    upstream::{client::UpstreamClient, headers::build_inference_headers},
};
use serde_json::{json, Value};
use std::collections::HashMap;

fn payload() -> ProviderAccountPayload {
    serde_json::from_value(
        json!({"adapter":"openai_compatible", "base_url":"https://fixture.invalid",
        "api_key":"selected-fixture", "request_client_profile":"codex_cli"}),
    )
    .unwrap()
}

fn title_request() -> Value {
    json!({"model":"gpt-fixture", "stream":true, "instructions":"title instructions",
        "input":[{"id":"msg_fixture", "type":"message", "role":"developer",
            "content":[{"type":"input_text","text":"Preserve developer priority."}]}],
        "tools":[], "tool_choice":"auto", "parallel_tool_calls":true,
        "store":false, "include":["reasoning.encrypted_content"],
        "reasoning":{"effort":"low","summary":"auto"},
        "prompt_cache_key":"fixture-session", "client_metadata":{"thread_id":"fixture-thread"},
        "future_vendor_field":{"opaque":[1,2,3]}})
}

#[test]
fn codex_native_fast_and_persistent_preserve_turn_budget_goal_and_replay() {
    for extra in [
        json!({"service_tier":"fast","reasoning":{"effort":"disabled","summary":"auto"},
            "client_metadata":{"turn_id":"fixture","x-codex-turn-metadata":"{\"reasoning_effort\":\"persistent\"}"},
            "stream_options":{"reasoning_summary_delivery":"sequential_cutoff"}}),
        json!({"service_tier":"priority", "reasoning":{"effort":"high","summary":"auto"}}),
        json!({"service_tier":"priority","reasoning":{"effort":"disabled","summary":"auto"},
            "client_metadata":{"turn_id":"fixture","x-codex-turn-metadata":"{\"reasoning_effort\":\"persistent\"}"},
            "stream_options":{"reasoning_summary_delivery":"sequential_cutoff"}}),
    ] {
        let mut body = title_request();
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        body["model"] = json!("gpt-6.3-astra");
        body["input"] = json!([
            {"type":"message","role":"developer","content":[{"type":"input_text","text":"<persistent_mode>fixture</persistent_mode>"}],
             "internal_chat_message_metadata_passthrough":{"content_item_kinds":["persistent_mode.instructions"]}},
            {"type":"function_call_output","namespace":"agent","name":"goal_objective","id":"fco_00000000-0000-4000-8000-000000000004","output":"fixture",
             "internal_chat_message_metadata_passthrough":{"turn_id":"00000000-0000-4000-8000-000000000005","create_time":10.5}},
            {"type":"configuration_update","reasoning":{"effort":"disabled"}},
            {"type":"reasoning","id":"rs_fixture","encrypted_content":"opaque","summary":[]},
            {"type":"message","role":"user","content":"next"}]);
        let req = normalize_responses(body.clone()).unwrap();
        for base in [
            "https://fixture.invalid",
            "https://api.openai.com/v1",
            "https://fixture.invalid/chatgpt.com/backend-api/codex",
            "https://chatgpt.com/backend-api/codex",
        ] {
            let mut provider = payload();
            provider.base_url = base.into();
            provider.responses_path = Some("/responses".into());
            let plan =
                UpstreamClient::build_request_plan(&provider, &req, "gpt-6.3-astra", true).unwrap();
            let mut expected = body.clone();
            if base == "https://chatgpt.com/backend-api/codex" {
                expected["service_tier"] = json!("priority");
            }
            assert_eq!(plan.body.unwrap(), expected);
            assert_eq!(req.raw_body, body);
        }
    }
}

#[test]
fn codex_native_public_persistent_preserves_clock_deadline_and_renewal() {
    let mode = json!({"experimental":{"persistent":{"deadline":"24h"},"future":[{"keep":true}]}});
    let body = json!({"model":"gpt-6.3-astra","reasoning":mode,"tools":[{"type":"clock"}],
        "background":true,"stream":true,"previous_response_id":"resp_fixture","input":[
            {"type":"reasoning_deadline","id":"rd_1","deadline":"2026-12-25T06:00:00Z","reason":"activated"},
            {"type":"current_time_reminder","id":"ctr_1","current_time":"2026-12-24T06:00:00Z"},
            {"type":"clock_call","id":"cc_1","call_id":"call_1"},
            {"type":"clock_call_output","id":"cco_1","call_id":"call_1","output":"2026-12-24T06:02:00Z"},
            {"type":"configuration_update","reasoning":mode}]});
    let req = normalize_responses(body.clone()).unwrap();
    let plan = UpstreamClient::build_request_plan(&payload(), &req, "gpt-6.3-astra", true).unwrap();
    assert_eq!(plan.body.unwrap(), body);
}

#[test]
fn codex_native_empty_tools_preserve_every_original_json_value() {
    let original = title_request();
    let req = normalize_responses(original.clone()).unwrap();
    let plan = UpstreamClient::build_request_plan(&payload(), &req, "gpt-fixture", true).unwrap();
    assert_eq!(plan.body.unwrap(), original);
}

#[test]
fn codex_native_unknown_tools_are_not_an_injection_signal() {
    let mut original = title_request();
    original["tools"] = json!([{"type":"future_codex_tool", "opaque":{"schema":"untouched"}}]);
    let req = normalize_responses(original.clone()).unwrap();
    let plan = UpstreamClient::build_request_plan(&payload(), &req, "gpt-fixture", true).unwrap();
    assert_eq!(plan.body.unwrap(), original);
}

#[test]
fn codex_native_identity_is_retained_without_inventing_version_or_browser_headers() {
    let req = normalize_responses(title_request()).unwrap();
    for (origin, ua) in [
        (
            "codex_exec",
            "codex_exec/0.155.1 (Windows 10.0.26200; x86_64) unknown (codex_exec; 0.155.1)",
        ),
        (
            "codex-tui",
            "codex-tui/0.155.1 (Windows 10.0.26200; x86_64) xterm-256color (codex-tui; 0.155.1)",
        ),
    ] {
        let extra = HashMap::from([
            ("originator".into(), origin.into()),
            ("user-agent".into(), ua.into()),
            ("session-id".into(), "fixture-session".into()),
            (
                "x-codex-beta-features".into(),
                "remote_compaction_v2".into(),
            ),
        ]);
        let headers = build_inference_headers(&payload(), &req, "gpt-fixture", Some(&extra));
        assert_eq!(headers["originator"], origin);
        assert_eq!(headers["user-agent"], ua);
        assert_eq!(headers["accept"], "text/event-stream");
        assert!(!headers.contains_key("version"));
        assert_eq!(headers["session-id"], "fixture-session");
        assert_eq!(headers["authorization"], "Bearer selected-fixture");
    }
}

#[test]
fn codex_native_explicit_accept_and_provider_authentication_remain_authoritative() {
    let req = normalize_responses(title_request()).unwrap();
    let extra = HashMap::from([
        ("accept".into(), "*/*".into()),
        ("session-id".into(), "inbound-session".into()),
    ]);
    let mut provider = payload();
    let headers = build_inference_headers(&provider, &req, "gpt-fixture", Some(&extra));
    assert_eq!(headers["accept"], "*/*");
    provider
        .headers
        .insert("Accept".into(), "application/json".into());
    let headers = build_inference_headers(&provider, &req, "gpt-fixture", Some(&extra));
    assert_eq!(headers["accept"], "application/json");
    provider.adapter = "custom_http".into();
    provider.auth_header_name = Some("session-id".into());
    provider.auth_token = Some("provider-owned".into());
    let headers = build_inference_headers(&provider, &req, "gpt-fixture", Some(&extra));
    assert_eq!(headers["session-id"], "provider-owned");
}
