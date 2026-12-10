use super::*;
use crate::{
    protocol::{openai, responses},
    routing::candidate::ProviderAccountPayload,
};
use serde_json::{json, Value};

fn chat(extra: Value) -> crate::protocol::canonical::CanonicalRelayRequest {
    let mut body = json!({"model":"fixture-model","messages":[{"role":"user","content":"你好"}]});
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    openai::normalize_chat_completions(body).unwrap()
}

fn material() -> ProviderAccountPayload {
    serde_json::from_value(json!({
        "adapter":ADAPTER,"base_url":BASE_URL,"auth_mode":AUTH_MODE,"api_key":"fixture-token"
    }))
    .unwrap()
}

fn tool() -> Value {
    json!({"type":"function","function":{"name":"exec_command","parameters":{"type":"object","properties":{}}}})
}

#[test]
fn dots_fixed_material_rejects_transport_escape_hatches() {
    let good = material();
    assert!(validate(&good).is_ok());
    for (field, value) in [
        ("base_url", json!("https://example.invalid")),
        (
            "base_url",
            json!("https://codex-cloud-backend.chatgpt.com/grpc"),
        ),
        ("adapter", json!("openai_compatible")),
        ("auth_mode", json!("bearer")),
        ("api_key", json!("{\"access_token\":\"wrong-material\"}")),
        ("extra_body", json!({"model":"other"})),
        ("responses_path", json!("/responses")),
        ("headers", json!({"Authorization":"Bearer wrong"})),
        (
            "headers",
            json!({"ChatGPT-Account-ID":"a","chatgpt-account-id":"b"}),
        ),
        ("call_flow", json!({"call_adapter":"openai"})),
    ] {
        let mut bad = serde_json::to_value(&good).unwrap();
        bad[field] = value;
        assert!(
            validate(&serde_json::from_value(bad).unwrap()).is_err(),
            "{field}"
        );
    }
}

#[test]
fn dots_empty_pool_and_optional_account_header_do_not_read_local_auth() {
    let mut payload = material();
    payload.api_key.clear();
    payload
        .headers
        .insert("ChatGPT-Account-ID".into(), "fixture-account".into());
    assert!(validate(&payload).is_ok());
    payload
        .headers
        .insert("Cookie".into(), "session=fixture".into());
    assert!(validate(&payload).is_err());
}

#[test]
fn dots_prepares_observed_rpc_fields_without_default_model_or_effort() {
    let prepared = request::prepare(&chat(json!({})), "fixture-model").unwrap();
    assert_eq!(prepared.prewarm["threadSource"], "aeon_child");
    assert_eq!(prepared.prewarm["deferredEnvironment"], true);
    assert_eq!(
        prepared.add_message["input"]["values"][0]["text"]["text"],
        "你好"
    );
    assert!(prepared.add_message.get("effort").is_none());
    assert!(prepared.add_message.get("threadId").is_none());
    assert!(prepared.tool_results.is_empty());
}

#[test]
fn dots_rejects_controls_without_lossless_mapping() {
    for extra in [
        json!({"temperature":0.1}),
        json!({"max_tokens":40}),
        json!({"n":2}),
        json!({"previous_response_id":"resp_previous"}),
        json!({"store":true}),
        json!({"parallel_tool_calls":"false"}),
        json!({"response_format":{"type":"json_object"}}),
        json!({"tool_choice":"required"}),
        json!({"service_tier":"priority"}),
        json!({"reasoning":{"effort":"high","summary":"auto"}}),
        json!({"reasoning_effort":"bogus"}),
        json!({"dot_url":"https://chatgpt.com/dots/opaque"}),
        json!({"instructions":"不能静默忽略"}),
        json!({"input":"不能静默忽略"}),
        json!({"stream":true,"stream_options":{"include_usage":"false"}}),
        json!({"stream_options":{"include_usage":true}}),
    ] {
        let error = request::prepare(&chat(extra.clone()), "fixture-model")
            .err()
            .unwrap();
        assert!(!error.retryable, "{extra}");
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
    }
}

#[test]
fn dots_prepares_single_choice_and_required_client_tool() {
    let prepared = request::prepare(
        &chat(json!({"n":1,"parallel_tool_calls":false,"tools":[tool()],"tool_choice":"required"})),
        "fixture-model",
    )
    .unwrap();
    assert!(prepared.required_tool);
    assert!(prepared.serial_tools);
    assert!(!prepared.desktop_bridge);
    assert!(prepared.prewarm["developerInstructions"]
        .as_str()
        .unwrap()
        .contains("Call at least one connected client tool"));
    assert!(prepared.add_message.get("developerInstructions").is_none());
    assert!(prepared.add_message.get("n").is_none());
}

#[test]
fn dots_empty_responses_include_is_identical_to_omitting_it() {
    let mut body = json!({"model":"fixture-model","stream":true,"input":"hello"});
    let baseline = request::prepare(
        &responses::normalize_responses(body.clone()).unwrap(),
        "fixture-model",
    )
    .unwrap();
    body["include"] = json!([]);
    let req = responses::normalize_responses(body).unwrap();
    let prepared = request::prepare(&req, "fixture-model").unwrap();
    assert_eq!(prepared.prewarm, baseline.prewarm);
    assert_eq!(prepared.add_message, baseline.add_message);
    assert_eq!(prepared.signature, baseline.signature);

    // Checks must apply to the canonical extra map as well as the raw body.
    let mut req = req;
    req.extra
        .insert("include".into(), json!(["file_search_call.results"]));
    assert!(request::prepare(&req, "fixture-model").is_err());
    assert!(request::prepare(&chat(json!({"include":[]})), "fixture-model").is_err());
}

#[test]
fn dots_function_aliases_and_signature_bind_tool_configuration() {
    let req = chat(json!({"tools":[tool()],"reasoning_effort":"high","service_tier":"fast"}));
    let prepared = request::prepare(&req, "fixture-model").unwrap();
    assert_eq!(prepared.tool_names["gateway_tool_0"].name, "exec_command");
    assert_eq!(
        prepared.prewarm["dynamicTools"]["values"][0]["function"]["name"],
        "gateway_tool_0"
    );
    assert_eq!(prepared.add_message["effort"], "high");
    assert_eq!(prepared.prewarm["serviceTier"]["string"], "fast");
    let other = request::prepare(&req, "another-model").unwrap();
    assert_ne!(prepared.signature, other.signature);
}

#[test]
fn dots_tool_choice_none_disables_client_functions() {
    let prepared = request::prepare(
        &chat(json!({"tools":[tool()],"tool_choice":"none"})),
        "fixture-model",
    )
    .unwrap();
    assert!(prepared.tool_names.is_empty());
    assert!(prepared.prewarm.get("dynamicTools").is_none());
}

#[test]
fn dots_responses_tool_continuation_preserves_exact_id_and_text() {
    let req = responses::normalize_responses(json!({
        "model":"fixture-model", "input":[{"type":"function_call_output","call_id":"call_fixture","output":"测试通过"}],
        "tools":[{"type":"function","name":"read","parameters":{"type":"object"}}]
    })).unwrap();
    let prepared = request::prepare(&req, "fixture-model").unwrap();
    assert_eq!(prepared.tool_results.len(), 1);
    assert_eq!(prepared.tool_results[0].call_id, "call_fixture");
    assert_eq!(
        prepared.tool_results[0].content_items,
        vec![json!({"inputText":{"text":"测试通过"}})]
    );
}

#[test]
fn dots_rejects_duplicate_tools_results_images_and_trailing_system() {
    for extra in [
        json!({"tools":[tool(), tool()]}),
        json!({"messages":[{"role":"tool","tool_call_id":"same","content":"one"},{"role":"tool","tool_call_id":"same","content":"two"}]}),
        json!({"messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"https://example.invalid/image"}}]}]}),
        json!({"messages":[{"role":"user","content":"hi"},{"role":"system","content":"new"}]}),
    ] {
        assert!(request::prepare(&chat(extra), "fixture-model").is_err());
    }
}

#[test]
fn dots_full_history_does_not_resubmit_old_tool_results() {
    let req = chat(json!({"messages":[
        {"role":"user","content":"start"},
        {"role":"assistant","content":null,"tool_calls":[{"id":"old","type":"function","function":{"name":"read","arguments":"{}"}}]},
        {"role":"tool","tool_call_id":"old","content":"done"},
        {"role":"user","content":"continue"}
    ]}));
    let prepared = request::prepare(&req, "fixture-model").unwrap();
    assert!(prepared.tool_results.is_empty());
    assert!(prepared.add_message["input"]["values"][0]["text"]["text"]
        .as_str()
        .unwrap()
        .contains("continue"));
}

#[test]
fn dots_request_size_and_unsupported_ingress_are_bounded() {
    let mut req = chat(json!({"messages":[{"role":"user","content":"x".repeat(1024*1024+1)}]}));
    assert!(request::prepare(&req, "fixture-model").is_err());
    req = chat(json!({}));
    req.endpoint_kind = crate::protocol::canonical::EndpointKind::Messages;
    assert!(request::prepare(&req, "fixture-model").is_err());
}
