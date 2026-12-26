//! Compact planning and real loopback transport, with synthetic credentials.
use super::*;
use bytes::Bytes;

#[test]
fn compact_oauth_preset_is_independent_of_create_streaming_policy() {
    let model = "gpt-6.3-astra";
    let provider = crate::preset::compile_provider_account(
        &crate::preset::chatgpt_codex_oauth_official_api_preset(),
        &serde_json::from_value(json!({
            "base_url": crate::protocol::chatgpt::codex_client::BASE_URL,
            "api_key": "synthetic"
        }))
        .unwrap(),
    );
    let raw = json!({"model":model,"input":[{"role":"user","content":"fixture"}]});
    let mut req = responses::normalize_responses(raw.clone()).unwrap();
    assert!(provider.prefers_forced_streaming_responses(req.endpoint_kind));
    assert!(!UpstreamClient::uses_native_codex(&provider, &req, model));
    let compact = plan(&provider, &req, model).unwrap();
    assert_eq!(
        compact.url,
        "https://chatgpt.com/backend-api/codex/responses/compact"
    );
    assert_eq!(compact.body.unwrap(), raw);
    req.stream = true;
    assert!(UpstreamClient::uses_native_codex(&provider, &req, model));
    assert!(plan(&provider, &req, model).is_err());
}

fn payload(base: &str) -> ProviderAccountPayload {
    serde_json::from_value(json!({"adapter":"openai_compatible", "base_url":base,
        "api_key":"selected-secret", "request_client_profile":"codex_cli",
        "call_flow":{"native_compact":true,"fingerprint_adapter":"codex_cli"}}))
    .unwrap()
}

#[test]
fn codex_modes_fast_compact_adapts_only_the_official_codex_destination() {
    let model = "gpt-6.3-astra";
    let original =
        json!({"model":model,"input":[],"service_tier":"fast","opaque":{"service_tier":"fast"}});
    let req = responses::normalize_responses(original.clone()).unwrap();
    for (base, tier) in [
        (crate::protocol::chatgpt::codex_client::BASE_URL, "priority"),
        ("https://api.openai.com/v1", "fast"),
        (
            "https://fixture.invalid/chatgpt.com/backend-api/codex",
            "fast",
        ),
    ] {
        let mut provider = payload(base);
        provider.responses_path = Some("/responses".into());
        let mut expected = original.clone();
        expected["service_tier"] = json!(tier);
        assert_eq!(
            plan(&provider, &req, model).unwrap().body.unwrap(),
            expected
        );
        assert_eq!(req.raw_body, original);
    }
}

#[test]
fn compact_keeps_opaque_items_and_does_not_inject_generation_fields() {
    let body = json!({"model":"gpt-fixture","input":[
        {"type":"compaction","encrypted_content":"opaque"}],"future_field":true});
    let req = responses::normalize_responses(body.clone()).unwrap();
    for base in ["https://fixture.invalid", "https://fixture.invalid/v1"] {
        let plan = plan(&payload(base), &req, "gpt-fixture").unwrap();
        assert_eq!(plan.url, "https://fixture.invalid/v1/responses/compact");
        assert_eq!(plan.body.unwrap(), body);
    }
    let mut provider = payload("https://fixture.invalid");
    provider.responses_path = Some("/custom/responses?tenant=one".into());
    provider.extra_body = Some(
        serde_json::from_value(json!({"store":false,
        "instructions":"configured", "service_tier":"flex"}))
        .unwrap(),
    );
    let plan = plan(&provider, &req, "mapped").unwrap();
    assert_eq!(
        plan.url,
        "https://fixture.invalid/custom/responses/compact?tenant=one"
    );
    let body = plan.body.unwrap();
    assert_eq!(body["model"], "mapped");
    assert_eq!(body["instructions"], "configured");
    assert_eq!(body["service_tier"], "flex");
    assert!(body.get("store").is_none());
}

#[test]
fn compact_capability_is_not_inferred_from_fingerprint_or_lookalike_hosts() {
    let req = responses::normalize_responses(json!({"model":"gpt-fixture","input":[],
        "native_compact":true}))
    .unwrap();
    for base in [
        "https://fixture.invalid",
        "https://api.openai.com.invalid",
        "https://api.openai.com@fixture.invalid",
        "http://api.openai.com",
        "https://api.openai.com:444",
        "https://fixture.invalid/chatgpt.com/backend-api/codex",
    ] {
        let mut provider = payload(base);
        provider.call_flow = None;
        assert!(plan(&provider, &req, "gpt-fixture").is_err(), "{base}");
        provider.responses_path = Some("/responses".into());
        assert!(plan(&provider, &req, "gpt-fixture").is_err(), "{base}");
    }
    let mut provider = payload("https://api.openai.com/v1");
    provider.call_flow = None;
    assert!(plan(&provider, &req, "gpt-fixture").is_ok());
    provider.call_flow = Some(serde_json::from_value(json!({"native_compact":false})).unwrap());
    assert!(plan(&provider, &req, "gpt-fixture").is_err());
}

#[test]
fn compact_refuses_create_or_missing_window_without_replay() {
    let malformed = decode_reply(b"not JSON").unwrap_err();
    assert_eq!(
        malformed.code.as_deref(),
        Some("invalid_native_compact_response")
    );
    assert!(!malformed.is_retryable() && !malformed.should_fallback());
    for reply in [
        json!({"object":"response","output":[]}),
        json!({"output":[{"type":"compaction"}]}),
        json!({"output":[{"type":"message"}]}),
        json!({"object":"response","output":[{"type":"compaction","encrypted_content":"opaque"}]}),
    ] {
        let error = decode_reply(&serde_json::to_vec(&reply).unwrap()).unwrap_err();
        assert_eq!(error.http_status, Some(502));
        assert!(!error.is_retryable() && !error.should_fallback());
    }
}

#[test]
fn compact_rejects_incompatible_transport_and_streaming() {
    let req = responses::normalize_responses(json!({"model":"gpt-fixture","input":[]})).unwrap();
    let mut provider = payload("https://fixture.invalid");
    provider.adapter = "anthropic_compatible".into();
    assert!(plan(&provider, &req, "gpt-fixture").is_err());
    let mut req = req;
    req.stream = true;
    assert!(plan(&payload("https://fixture.invalid"), &req, "gpt-fixture").is_err());
}

#[tokio::test]
async fn compact_native_transport_preserves_raw_request_and_replaces_credentials() {
    let (base, receiver) = super::super::tests::receiver().await;
    let raw = b"{ \"model\":\"gpt-fixture\", \"input\":[], \"instructions\":\"summarize\" }\n";
    let req = responses::normalize_responses(serde_json::from_slice(raw).unwrap()).unwrap();
    let wire = NativeRequestWire {
        native_session: None,
        compact: true,
        websocket: None,
        connection: None,
        body: Bytes::copy_from_slice(raw),
        query: Some("x=1&x=2".into()),
        client_request_id: false,
        header_order: vec![],
    };
    let extra = HashMap::from([
        ("authorization".into(), "Bearer caller-secret".into()),
        ("x-openai-subagent".into(), "compact".into()),
    ]);
    let reply = UpstreamClient::new(5)
        .execute_json_with_wire(
            "fixture",
            ProviderExecutionMode::DirectHttp,
            &payload(&base),
            &req,
            "gpt-fixture",
            Some(&extra),
            Some(&wire),
        )
        .await
        .unwrap();
    assert_eq!(reply["future_reply"], true);
    let captured = tokio::time::timeout(Duration::from_secs(5), receiver)
        .await
        .unwrap()
        .unwrap();
    let end = captured.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    assert_eq!(&captured[end + 4..], raw);
    let headers = std::str::from_utf8(&captured[..end]).unwrap();
    assert!(headers.starts_with("POST /v1/responses/compact?x=1&x=2 HTTP/1.1\r\n"));
    assert!(headers.contains("authorization: Bearer selected-secret\r\n"));
    assert!(headers.contains("x-openai-subagent: compact\r\n"));
    assert!(!headers.contains("caller-secret"));
}

#[test]
fn compact_normalizes_standalone_function_call_output_missing_call_id() {
    let raw = json!({
        "model": "gpt-fixture",
        "input": [
            {"type": "message", "role": "user", "content": "hi"},
            {"type": "function_call_output", "output": "standalone context"}
        ]
    });
    let req = responses::normalize_responses(raw).unwrap();
    let planned = plan(&payload("https://fixture.invalid/v1"), &req, "gpt-fixture")
        .unwrap()
        .body
        .unwrap();
    assert_eq!(planned["input"][1]["type"], "message");
    assert_eq!(planned["input"][1]["role"], "user");
}
