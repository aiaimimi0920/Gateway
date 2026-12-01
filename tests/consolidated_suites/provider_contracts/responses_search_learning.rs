//! Real loopback Responses requests through stage_send and the normal attempt budget.
#[path = "../../pipeline_send_runtime/config.rs"]
mod config;
#[path = "../../pipeline_send_runtime/fixture.rs"]
mod fixture;
#[path = "../../support/mod.rs"]
mod support;

use axum::{
    http::StatusCode,
    response::{IntoResponse, Redirect},
    routing::post,
    Json, Router,
};
use futures::StreamExt;
use neuro_gateway::{
    error::GatewayError,
    pipeline::{stage_send, PipelineContext, PipelineOutput},
    protocol::responses::normalize_responses,
    routing::candidate::RouteCandidate,
};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const STRICT: &str = "Failed to deserialize the JSON body into the target type: tools[28].type: unknown variant `web_search`, expected `function` or `namespace` at line 1 column 465525";

fn body(stream: bool) -> Value {
    let mut tools: Vec<_> = (0..27)
        .map(|n| json!({"type":"function","name":format!("f{n}"),"parameters":{"type":"object"}}))
        .collect();
    tools.push(
        json!({"type":"namespace","name":"ns","tools":[{"type":"function","name":"web_search"}]}),
    );
    tools.push(json!({"type":"web_search","external_web_access":false}));
    json!({"model":"alias","input":"synthetic","stream":stream,"tools":tools,"include":["reasoning.encrypted_content","web_search_call.action.sources"]})
}
async fn run(
    state: &fixture::TestState,
    candidate: &RouteCandidate,
    raw: Value,
) -> (Result<(), GatewayError>, u32) {
    let mut ctx = PipelineContext::new(normalize_responses(raw).unwrap(), None);
    ctx.candidates = vec![candidate.clone()];
    let result = tokio::time::timeout(fixture::DEADLINE, stage_send::run(&mut ctx, &state.state))
        .await
        .unwrap();
    let result = match result {
        Ok(PipelineOutput::Json(v)) => {
            assert_eq!(v["id"], "r_test");
            Ok(())
        }
        Ok(PipelineOutput::Sse(mut s)) => {
            let mut bytes = Vec::new();
            while let Some(chunk) = s.next().await {
                bytes.extend_from_slice(&chunk.unwrap());
            }
            assert!(String::from_utf8(bytes).unwrap().lines().any(|line| {
                line.strip_prefix("data:")
                    .and_then(|v| serde_json::from_str::<Value>(v.trim()).ok())
                    .is_some_and(|v| {
                        v["type"] == "response.completed" && v["response"]["id"] == "r_test"
                    })
            }));
            Ok(())
        }
        Ok(_) => panic!("unexpected response"),
        Err(e) => Err(e),
    };
    (result, ctx.route_attempt_count())
}

async fn exercise(stream: bool) {
    let state = fixture::TestState::new();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::<Value>::new()));
    let captured = seen.clone();
    let app=Router::new().route("/v1/responses",post(move |Json(v):Json<Value>|{
        let cap=captured.clone();
        async move {
            let offered=v["tools"].as_array().unwrap().iter().any(|v|v["type"]=="web_search");
            cap.lock().unwrap().push(v.clone());
            if v["input"]=="wrong-index" {return (StatusCode::BAD_REQUEST,STRICT.replace("[28]","[1]")).into_response()}
            if v["input"]=="repeat" || (offered && v["model"]=="upstream-model") {
                return if stream {(StatusCode::BAD_REQUEST,Json(json!({"error":{"code":"unsupported_web_search","message":"Unsupported tool"}}))).into_response()}
                else {(StatusCode::BAD_REQUEST,STRICT).into_response()}
            }
            if v["stream"]==true {return ([("content-type","text/event-stream")],"data: {\"type\":\"response.completed\",\"response\":{\"id\":\"r_test\",\"status\":\"completed\",\"output\":[]}}\n\n").into_response()}
            Json(json!({"id":"r_test","object":"response","status":"completed","output":[]})).into_response()
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut candidate = fixture::candidate_at(&base, "site");
    candidate.payload.responses_path = Some("/v1/responses".into());
    candidate.payload.discovered_protocols = serde_json::from_value(json!([{
        "protocol":"responses","api_base":base,"verified_models":["upstream-model","other"]
    }]))
    .unwrap();
    candidate.supported_protocol_families = vec!["openai_responses".into()];
    let raw = body(stream);
    let mut wrong = raw.clone();
    wrong["input"] = json!("wrong-index");
    let (err, n) = run(&state, &candidate, wrong).await;
    assert!(err.is_err());
    assert_eq!(n, 1);
    let (ok, n) = run(&state, &candidate, raw.clone()).await;
    ok.unwrap();
    assert_eq!(n, 2);
    {
        let records = seen.lock().unwrap();
        let mut expected = records[1].clone();
        assert_eq!(expected["tools"][28]["type"], "web_search");
        expected["tools"].as_array_mut().unwrap().pop();
        expected["include"] = json!(["reasoning.encrypted_content"]);
        assert_eq!(
            records[2], expected,
            "only optional search fields may change"
        );
    }
    let (ok, n) = run(&state, &candidate, raw.clone()).await;
    ok.unwrap();
    assert_eq!(n, 1);
    assert_eq!(
        seen.lock().unwrap()[3]["tools"].as_array().unwrap().len(),
        28
    );
    for choice in [
        json!({"type":"web_search"}),
        json!({"type":"allowed_tools","tools":[{"type":"web_search"}]}),
    ] {
        let mut forced = raw.clone();
        forced["tool_choice"] = choice;
        let (err, n) = run(&state, &candidate, forced).await;
        assert_eq!(
            err.unwrap_err().code.as_deref(),
            Some("unsupported_web_search")
        );
        assert_eq!(n, 0);
    }
    let mut other = candidate.clone();
    other.upstream_model = Some("other".into());
    let (ok, n) = run(&state, &other, raw.clone()).await;
    ok.unwrap();
    assert_eq!(n, 1);
    assert_eq!(seen.lock().unwrap()[4]["tools"][28]["type"], "web_search");
    other = candidate.clone();
    other.provider_account_id.push_str("-other");
    let mut repeat = raw;
    repeat["input"] = json!("repeat");
    let (err, n) = run(&state, &other, repeat).await;
    assert!(err.is_err());
    assert_eq!(n, 2);
    assert_eq!(seen.lock().unwrap().len(), 7);
    // The rejection is local to the first model. Only the authorized fallback
    // is sent, and it must receive the original required-search declaration.
    let mut fallback = candidate.clone();
    fallback.upstream_model = Some("other".into());
    fallback.provider_account_id.push_str("-fallback");
    let mut forced = body(false);
    forced["tool_choice"] = json!({"type":"web_search"});
    let mut denied = PipelineContext::new(normalize_responses(forced.clone()).unwrap(), None);
    denied.candidates = vec![candidate.clone(), fallback.clone()];
    let error = stage_send::run(&mut denied, &state.state)
        .await
        .err()
        .unwrap();
    assert_eq!(
        error.code.as_deref(),
        Some("provider_fallback_not_authorized")
    );
    assert_eq!(denied.route_attempt_count(), 0);
    let mut ctx = PipelineContext::new(normalize_responses(forced).unwrap(), None);
    ctx.candidates = vec![candidate, fallback];
    fixture::authorize_candidates(&mut ctx);
    stage_send::run(&mut ctx, &state.state).await.unwrap();
    assert_eq!(ctx.route_attempt_count(), 1);
    {
        let records = seen.lock().unwrap();
        assert_eq!(records.len(), 8);
        assert_eq!(records[7]["model"], "other");
        assert_eq!(records[7]["tools"][28]["type"], "web_search");
        assert_eq!(records[7]["tool_choice"]["type"], "web_search");
    }
    server.abort();
    let _ = server.await;
    state.finish().await;
}

#[tokio::test]
async fn learns_from_indexed_http_400_and_resends_buffered_request() {
    exercise(false).await;
}
#[tokio::test]
async fn learns_from_typed_http_400_and_resends_stream_before_handoff() {
    exercise(true).await;
}

#[tokio::test]
async fn redirected_400_neither_retries_nor_teaches_even_when_final_url_matches() {
    let state = fixture::TestState::new();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let records = Arc::new(Mutex::new(Vec::new()));
    let captured = records.clone();
    let app = Router::new().route(
        "/v1/responses",
        post(move |uri: axum::http::Uri, Json(v): Json<Value>| {
            let captured = captured.clone();
            async move {
                let mut seen = captured.lock().unwrap();
                seen.push((
                    uri.query().map(str::to_owned),
                    v["tools"][28]["type"].clone(),
                ));
                match seen.len() {
                    1 | 3 => Redirect::temporary("/v1/responses?backend=b").into_response(),
                    4 => Redirect::temporary("/v1/responses").into_response(),
                    2 | 5 => (StatusCode::BAD_REQUEST, STRICT).into_response(),
                    _ => Json(
                        json!({"id":"r_test","object":"response","status":"completed","output":[]}),
                    )
                    .into_response(),
                }
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut candidate = fixture::candidate_at(&base, "redirect");
    candidate.payload.responses_path = Some("/v1/responses".into());
    candidate.supported_protocol_families = vec!["openai_responses".into()];
    candidate.payload.discovered_protocols = serde_json::from_value(json!([{
        "protocol":"responses","api_base":base,"verified_models":["upstream-model"]
    }]))
    .unwrap();
    for success in [false, false, true] {
        let (result, n) = run(&state, &candidate, body(false)).await;
        assert_eq!(result.is_ok(), success);
        assert_eq!(n, 1);
    }
    {
        let seen = records.lock().unwrap();
        assert_eq!(
            seen.iter().map(|(q, _)| q.as_deref()).collect::<Vec<_>>(),
            [None, Some("backend=b"), None, Some("backend=b"), None, None]
        );
        assert!(seen.iter().all(|(_, tool)| tool == "web_search"));
    }
    server.abort();
    let _ = server.await;
    state.finish().await;
}
