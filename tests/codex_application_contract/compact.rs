//! Synthetic OAuth preset, with a declared native relay on an ephemeral loopback port.
use super::fixture::{Capture, Fixture};
use axum::{extract::State, http::HeaderMap, response::IntoResponse, Json};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn oauth() -> Value {
    json!({"id":"oauth","preset":"chatgpt-codex-oauth-official-api",
        "base_url":"$base/backend-api/codex","request_client_profile":"codex_cli",
        "call_flow":{"native_compact":true,"fingerprint_adapter":"codex_cli"},
        "explicit_credentials_only":true,"supported_models":["gpt-6.3-astra"],
        "model_map":{"gpt-fixture":"gpt-6.3-astra"},
        "credentials":[{"id":"unused","enabled":false,"api_key":"disabled"},
            {"id":"selected","api_key":"selected-fixture","headers":{"Chatgpt-Account-Id":"acct-fixture"}}]})
}

fn generic() -> Value {
    json!({"id":"generic","base_url":"$base","adapter":"openai_compatible",
        "api_key":"not-selected","request_client_profile":"codex_cli",
        "supported_models":["gpt-fixture"]})
}

fn compacted() -> Value {
    json!({"id":"cmp_fixture","object":"response.compaction","future_field":17,
        "output":[{"type":"message","role":"user","id":"msg_fixture","content":[{"type":"input_text","text":"synthetic"}]},
            {"type":"compaction","id":"cmp_1","encrypted_content":"AA+/opaque==","future":{"sequence":[3,1]}},
            {"type":"reasoning","id":"rs_1","summary":[],"encrypted_content":"opaque-reasoning"}],
        "usage":{"input_tokens":1450,"input_tokens_details":{"cached_tokens":1024},"output_tokens":3,"total_tokens":1453}})
}

pub(super) async fn window(
    State(capture): State<Arc<Mutex<Capture>>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    capture.lock().unwrap().requests.push((headers, body));
    Json(compacted())
}

pub(super) async fn create(
    State(capture): State<Arc<Mutex<Capture>>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    capture.lock().unwrap().requests.push((headers, body));
    let event = json!({"type":"response.completed","response":{"id":"resp_fixture","object":"response",
        "status":"completed","service_tier":"default","model":"gpt-6.3-astra","output":[{"type":"message","role":"assistant",
        "content":[{"type":"output_text","text":"continued"}]}],"usage":{"input_tokens":6,"output_tokens":1,"total_tokens":7}}});
    (
        [("content-type", "text/event-stream")],
        format!("event: response.completed\ndata: {event}\n\n"),
    )
}

async fn post(f: &Fixture, token: &str, path: &str, body: &Value) -> reqwest::Response {
    f.http
        .post(format!("{}/v1/responses{path}", f.base))
        .bearer_auth(token)
        .header("session-id", "session-fixture")
        .header("thread-id", "thread-fixture")
        .header("chatgpt-account-id", "spoofed")
        .json(body)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn compact_oauth_round_trip_and_both_create_modes() {
    let f = Fixture::with_providers(json!([generic(), oauth()])).await;
    let (id, token) = f.key(4).await;
    let mut raw = json!({"model":"gpt-fixture","instructions":"fixture","prompt_cache_key":"stable",
        "input":[{"type":"message","role":"user","content":"synthetic"},
        {"type":"function_call","name":"lookup","namespace":"demo","arguments":"{}","call_id":"call_1"},
        {"type":"function_call_output","call_id":"call_1","output":"fixture"}],
        "tools":[{"type":"function","name":"lookup","parameters":{"type":"object"}}],"future":true});
    let reply = post(&f, &token, "/compact", &raw).await;
    assert!(
        reply.status().is_success(),
        "{}",
        reply.text().await.unwrap()
    );
    let reply: Value = reply.json().await.unwrap();
    assert_eq!(reply, compacted());
    let mut input = reply["output"].clone();
    input
        .as_array_mut()
        .unwrap()
        .push(json!({"role":"user","content":"continue"}));
    for stream in [true, false] {
        let body = json!({"model":"gpt-fixture","input":input,"stream":stream,"prompt_cache_key":"stable",
            "tools":[{"type":"custom","name":"edit","format":{"type":"text"}}]});
        let response = post(&f, &token, "", &body).await;
        let status = response.status();
        let text = response.text().await.unwrap();
        assert!(
            status.is_success() && text.contains("continued"),
            "{status} {text}"
        );
        assert_eq!(text.contains("event: response.completed"), stream, "{text}");
        if !stream {
            assert_eq!(
                serde_json::from_str::<Value>(&text).unwrap()["service_tier"],
                "default"
            );
        }
    }
    f.wait_balance(&id, 1).await;
    {
        let c = f.capture.lock().unwrap();
        assert_eq!(
            c.paths,
            [
                "/backend-api/codex/responses/compact",
                "/backend-api/codex/responses",
                "/backend-api/codex/responses"
            ]
        );
        raw["model"] = json!("gpt-6.3-astra");
        assert_eq!(c.requests[0].1, raw);
        for (index, (headers, body)) in c.requests.iter().enumerate() {
            assert_eq!(headers["authorization"], "Bearer selected-fixture");
            assert_eq!(headers["chatgpt-account-id"], "acct-fixture");
            assert_eq!(headers["session-id"], "session-fixture");
            assert_eq!(headers["thread-id"], "thread-fixture");
            assert_eq!(body["model"], "gpt-6.3-astra");
            assert_eq!(body["prompt_cache_key"], "stable");
            if index != 0 {
                assert_eq!(body["input"], input);
                assert_eq!(body["tools"][0]["type"], "custom");
                assert_eq!(body["stream"], true);
            }
        }
    }
    f.stop().await;
}

fn goal_context() -> Value {
    json!({"type":"function_call_output","namespace":"agent","name":"goal_objective",
        "id":"fco_00000000-0000-4000-8000-000000000001","output":"Fixture objective"})
}

pub(super) fn desktop_goal() -> Value {
    let mut goal = goal_context();
    goal["internal_chat_message_metadata_passthrough"] = json!({
        "turn_id":"00000000-0000-7000-8000-000000000002", "create_time":1780000000.125
    });
    goal
}

fn browser_tabs() -> Value {
    json!({
        "type":"function_call_output","namespace":"agent","name":"browser_tabs",
        "id":"fco_00000000-0000-4000-8000-000000000003","output":"Open tabs:\n- Fixture preview",
        "internal_chat_message_metadata_passthrough":{
            "turn_id":"00000000-0000-7000-8000-000000000004","create_time":1780000001.125
        }
    })
}

#[tokio::test]
async fn compact_browser_tabs_after_an_existing_window_survive_trigger_and_replay() {
    let f = Fixture::with_providers(json!([oauth()])).await;
    let (id, token) = f.key(5).await;
    let mut replay = compacted()["output"].clone();
    replay.as_array_mut().unwrap().extend([
        json!({"type":"function_call","name":"preview","arguments":"{}","call_id":"call_1"}),
        json!({"type":"function_call_output","call_id":"call_1","output":"opened"}),
        browser_tabs(),
        json!({"role":"user","content":"continue"}),
    ]);
    let mut trigger = replay.clone();
    trigger
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"compaction_trigger"}));
    let mut plain = browser_tabs();
    plain
        .as_object_mut()
        .unwrap()
        .remove("internal_chat_message_metadata_passthrough");
    let desktop =
        json!([{"type":"additional_tools","role":"developer","tools":[]}, browser_tabs()]);
    for (path, input) in [
        ("", trigger),
        ("", replay),
        ("/compact", json!([plain])),
        ("", desktop),
    ] {
        let mut body = json!({"model":"gpt-fixture","input":input});
        if path.is_empty() {
            body["stream"] = json!(true);
        }
        let reply = post(&f, &token, path, &body).await;
        let status = reply.status();
        let text = reply.text().await.unwrap();
        assert!(status.is_success(), "{status} {text}");
        let c = f.capture.lock().unwrap();
        assert_eq!(c.requests.last().unwrap().1["input"], input);
        assert_eq!(
            c.paths.last().unwrap(),
            &format!("/backend-api/codex/responses{path}")
        );
    }
    f.wait_balance(&id, 1).await;
    f.stop().await;
}

#[tokio::test]
async fn desktop_goal_and_persistent_survive_without_tool_declarations() {
    let f = Fixture::with_providers(json!([oauth()])).await;
    let (id, token) = f
        .key_with_policy(6, json!({"models":["gpt-6.3-astra"]}))
        .await;
    let mut run = desktop_goal();
    run["name"] = json!("automation_run");
    run["id"] = json!("fco_00000000-0000-4000-8000-000000000009");
    let mut body = json!({"model":"gpt-6.3-astra", "input":[desktop_goal()], "stream":true});
    for turn in 0..5 {
        match turn {
            1 => {
                body["input"]
                    .as_array_mut()
                    .unwrap()
                    .extend([run.clone(), json!({"role":"user","content":"continue"})]);
                body["stream"] = json!(false);
            }
            2 => {
                body["stream"] = json!(true);
                body["reasoning"] = json!({"effort":"disabled"});
                body["client_metadata"] =
                    json!({"x-codex-turn-metadata":"{\"reasoning_effort\":\"persistent\"}"});
            }
            3 => {
                body.as_object_mut().unwrap().remove("stream");
            }
            4 => {
                body.as_object_mut().unwrap().remove("client_metadata");
                body["input"] = json!([{"role":"developer","type":"message","content":[],
                    "internal_chat_message_metadata_passthrough":{"content_item_kinds":["persistent_mode.turn_budget"]}}]);
            }
            _ => {}
        }
        let reply = post(&f, &token, "", &body).await;
        let status = reply.status();
        let text = reply.text().await.unwrap();
        assert!(status.is_success(), "turn {turn}: {status} {text}");
        let c = f.capture.lock().unwrap();
        assert_eq!(c.requests.len(), turn + 1);
        let sent = &c.requests[turn].1;
        assert_eq!(sent["stream"], true);
        for key in [
            "model",
            "input",
            "reasoning",
            "client_metadata",
            "service_tier",
        ] {
            assert_eq!(sent.get(key), body.get(key), "turn {turn}: {key}");
        }
    }
    f.wait_balance(&id, 1).await;
    f.stop().await;
}

#[tokio::test]
async fn desktop_goal_after_tool_result_and_next_turn_preserve_native_input() {
    let f = Fixture::with_providers(json!([oauth()])).await;
    let (id, token) = f.key(3).await;
    let mut body = json!({"model":"gpt-fixture","stream":true,"input":[
        {"type":"additional_tools","role":"developer","tools":[{"type":"namespace",
            "name":"goals","tools":[{"type":"function","name":"create_goal","parameters":{"type":"object"}}]}]},
        {"role":"user","content":"Set a fixture goal"},
        {"type":"function_call","namespace":"goals","name":"create_goal","arguments":"{}","call_id":"call_fixture"},
        {"type":"function_call_output","call_id":"call_fixture","output":"created"},
        desktop_goal()
    ]});
    for turn in 0..2 {
        if turn == 1 {
            body["input"]
                .as_array_mut()
                .unwrap()
                .push(json!({"role":"user","content":"continue"}));
        }
        let reply = post(&f, &token, "", &body).await;
        let status = reply.status();
        let text = reply.text().await.unwrap();
        assert!(
            status.is_success() && text.contains("event: response.completed"),
            "{status} {text}"
        );
        let c = f.capture.lock().unwrap();
        assert_eq!(c.requests.len(), turn + 1);
        assert_eq!(c.requests[turn].1["input"], body["input"]);
    }
    f.wait_balance(&id, 1).await;
    f.stop().await;
}

#[tokio::test]
async fn desktop_goal_metadata_cannot_disguise_other_unlinked_outputs() {
    let f = Fixture::with_providers(json!([oauth()])).await;
    let (id, token) = f.key(2).await;
    let meta = "internal_chat_message_metadata_passthrough";
    for (key, value) in [
        ("namespace", json!("other")),
        ("name", json!("other")),
        ("id", json!("fco_invalid")),
        ("output", json!("")),
        ("call_id", Value::Null),
        (meta, Value::Null),
        ("turn_id", json!("bad")),
        ("create_time", json!("now")),
        ("create_time", json!(-1)),
        ("unexpected", json!(true)),
    ] {
        let mut goal = desktop_goal();
        if matches!(key, "turn_id" | "create_time" | "unexpected") {
            goal[meta][key] = value;
        } else {
            goal[key] = value;
        }
        let body = json!({"model":"gpt-fixture","stream":true,"input":[
            {"type":"additional_tools","role":"developer","tools":[]}, goal
        ]});
        let reply = post(&f, &token, "", &body).await;
        assert_eq!(reply.status().as_u16(), 400, "{key}");
        assert!(reply
            .text()
            .await
            .unwrap()
            .contains("responses_native_tools_required"));
    }
    assert!(f.capture.lock().unwrap().paths.is_empty());
    assert_eq!(f.balance(&id).await, 2);
    f.stop().await;
}

#[tokio::test]
async fn compact_goal_context_survives_trigger_and_replay_without_tool_declarations() {
    let f = Fixture::with_providers(json!([oauth()])).await;
    let (id, token) = f.key(4).await;
    let goal = goal_context();
    let mut replay = compacted()["output"].clone();
    replay.as_array_mut().unwrap().push(goal.clone());
    let trigger = json!([desktop_goal(), {"type":"compaction_trigger"}]);
    let compact = json!([desktop_goal()]);
    for (path, input) in [("", &replay), ("", &trigger), ("/compact", &compact)] {
        let mut body = json!({"model":"gpt-fixture","input":input,"prompt_cache_key":"stable"});
        if path.is_empty() {
            body["stream"] = json!(true);
        }
        let reply = post(&f, &token, path, &body).await;
        let status = reply.status();
        let text = reply.text().await.unwrap();
        assert!(status.is_success(), "{status} {text}");
        if path.is_empty() {
            assert!(text.contains("event: response.completed"), "{text}");
        } else {
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), compacted());
        }
        let c = f.capture.lock().unwrap();
        let sent = &c.requests.last().unwrap().1;
        assert_eq!(sent["input"], *input);
        assert_eq!(sent["prompt_cache_key"], "stable");
    }
    f.wait_balance(&id, 1).await;
    assert_eq!(
        f.capture.lock().unwrap().paths,
        [
            "/backend-api/codex/responses",
            "/backend-api/codex/responses",
            "/backend-api/codex/responses/compact",
        ]
    );
    f.stop().await;
}

#[tokio::test]
async fn compact_goal_context_does_not_allow_lossy_tool_repair() {
    let f = Fixture::with_providers(json!([oauth()])).await;
    let (id, token) = f.key(2).await;
    let mut invalid = goal_context();
    invalid["id"] = json!("not-a-context-id");
    let mut malformed_tabs = browser_tabs();
    malformed_tabs["internal_chat_message_metadata_passthrough"]["extra"] = json!(true);
    let mut linked_tabs = browser_tabs();
    linked_tabs["call_id"] = Value::Null;
    for output in [
        invalid,
        malformed_tabs,
        linked_tabs,
        json!({"type":"function_call_output","output":"orphan"}),
    ] {
        let mut input = compacted()["output"].clone();
        input
            .as_array_mut()
            .unwrap()
            .extend([goal_context(), output]);
        let body = json!({"model":"gpt-fixture","input":input,"stream":true});
        let reply = post(&f, &token, "", &body).await;
        assert_eq!(reply.status().as_u16(), 400);
        assert!(reply
            .text()
            .await
            .unwrap()
            .contains("responses_native_compact_required"));
    }
    assert!(f.capture.lock().unwrap().paths.is_empty());
    assert_eq!(f.balance(&id).await, 2);
    f.stop().await;
}

#[tokio::test]
async fn compact_denies_invalid_stream_and_auth_before_any_upstream_io() {
    let f = Fixture::with_providers(json!([oauth()])).await;
    let (id, token) = f.key(2).await;
    let mut body = json!({"model":"gpt-fixture","input":[]});
    let denied = post(&f, "invalid", "/compact", &body).await;
    assert!(
        matches!(denied.status().as_u16(), 401 | 403),
        "{}",
        denied.status()
    );
    for stream in [json!(true), json!(false), Value::Null] {
        body["stream"] = stream;
        let r = post(&f, &token, "/compact", &body).await;
        assert_eq!(r.status().as_u16(), 400);
        assert!(r
            .text()
            .await
            .unwrap()
            .contains("Compact does not accept stream"));
    }
    assert!(f.capture.lock().unwrap().paths.is_empty());
    assert_eq!(f.balance(&id).await, 2);
    f.stop().await;
}

#[tokio::test]
async fn compact_cannot_escape_provider_grant_or_convert_tools() {
    let mut xml = oauth();
    xml["id"] = json!("xml");
    xml["model_map"] = json!({"gpt-fixture":"text-only"});
    xml["supported_models"] = json!(["text-only"]);
    xml["credentials"] = json!([{"id":"text-account","api_key":"never-send"}]);
    let f = Fixture::with_providers(json!([generic(), xml, oauth()])).await;
    for provider in ["generic", "xml"] {
        let (id, token) = f
            .key_with_policy(
                2,
                json!({"models":["gpt-fixture"],"providerIds":[provider]}),
            )
            .await;
        let body = json!({"model":"gpt-fixture","input":"fixture","tools":[{"type":"function","name":"lookup","parameters":{"type":"object"}}]});
        let r = post(&f, &token, "/compact", &body).await;
        let status = r.status();
        let text = r.text().await.unwrap();
        assert_eq!(status.as_u16(), 400, "{text}");
        let code = if provider == "xml" {
            "responses_native_tools_required"
        } else {
            "responses_native_compact_required"
        };
        assert!(text.contains(code), "{text}");
        assert_eq!(f.balance(&id).await, 2);
    }
    assert!(f.capture.lock().unwrap().paths.is_empty());
    f.stop().await;
}

#[tokio::test]
async fn compact_denies_undeclared_and_chat_bridge_including_window_replay() {
    let mut bridge = generic();
    bridge["chat_completions_path"] = json!("/v1/chat/completions");
    bridge["call_flow"] = json!({"native_compact":true});
    let mut responses_only = generic();
    responses_only["responses_path"] = json!("/v1/responses");
    for provider in [generic(), responses_only, bridge] {
        let f = Fixture::with_providers(json!([provider])).await;
        let (id, token) = f.key(2).await;
        for (path, input) in [("/compact", json!([])), ("", compacted()["output"].clone())] {
            let body = json!({"model":"gpt-fixture","input":input,"native_compact":true});
            let r = post(&f, &token, path, &body).await;
            let status = r.status();
            let text = r.text().await.unwrap();
            assert_eq!(status.as_u16(), 400, "{text}");
            assert!(text.contains("responses_native_compact_required"), "{text}");
        }
        assert!(f.capture.lock().unwrap().paths.is_empty());
        assert_eq!(f.balance(&id).await, 2);
        f.stop().await;
    }
}
