use super::*;
use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::post, Json, Router};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Captures = Arc<Mutex<Vec<(String, Value)>>>;

async fn reply(
    State(captures): State<Captures>,
    headers: axum::http::HeaderMap,
    uri: axum::http::Uri,
    Json(body): Json<Value>,
) -> axum::response::Response {
    assert_eq!(headers.get("x-api-key").unwrap(), "fixture-token");
    assert!(!headers.contains_key("authorization"));
    assert_eq!(headers.get("x-fixture-tenant").unwrap(), "fixture");
    let path = uri.path().to_owned();
    captures.lock().unwrap().push((path.clone(), body.clone()));
    if body.to_string().contains("Reply with only OK.") {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"error":{"code":"request_too_small","message":"private detail"}})),
        )
            .into_response();
    }
    assert!(body.to_string().contains("test matrix"));
    if path.ends_with("/responses") {
        if body["stream"] != true {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error":{"code":"stream_required"}})),
            )
                .into_response();
        }
        assert_eq!(headers["accept"], "text/event-stream");
        return (
            [("content-type", "text/event-stream")],
            concat!(
            "data: {\"type\":\"response.output_text.delta\",\"delta\":\"Verified\"}\n\n",
            "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n",
        ),
        )
            .into_response();
    }
    Json(json!({"choices":[{"message":{"content":"Verified"},"finish_reason":"stop"}]}))
        .into_response()
}

#[tokio::test]
async fn tiny_request_falls_back_to_normal_runtime_plan_and_sse() {
    let calls = Captures::default();
    let router = Router::new()
        .route("/v1/chat/completions", post(reply))
        .route("/v1/responses", post(reply))
        .with_state(calls.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let account: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter":"openai_compatible","base_url":base,"api_key":"fixture-token",
        "auth_mode":"x-api-key", "headers":{"x-fixture-tenant":"fixture"},
        "call_flow":{"call_adapter":"openai","fingerprint_adapter":"auto","special_adapter":"none"}
    }))
    .unwrap();
    let models = ["gpt-fixture".into()];
    let result = discover_with_account(&base, "fixture-token", &models, Some(&account))
        .await
        .unwrap();
    assert_eq!(result.protocols.len(), 2);
    assert_eq!(result.probes.len(), 2);
    for probe in &result.probes {
        assert_eq!(probe.attempts[0].status, "request_too_small");
        assert_eq!(probe.attempts.last().unwrap().status, "supported");
        assert!(probe.attempts.len() <= 3);
    }
    let observed = calls.lock().unwrap();
    assert_eq!(observed.len(), 5);
    // Check the Responses body has normal runtime defaults rather than the
    // old hand-written minimal request.
    let (_, body) = observed
        .iter()
        .find(|(path, body)| path.ends_with("/responses") && body["stream"] == true)
        .unwrap();
    assert_eq!(body["model"], "gpt-fixture");
    assert_eq!(body["parallel_tool_calls"], true);
    assert!(!serde_json::to_string(&result)
        .unwrap()
        .contains("fixture-token"));
    drop(observed);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn repeated_short_request_rejection_remains_unconfirmed() {
    let tally = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = tally.clone();
    let router = Router::new().route(
        "/v1/chat/completions",
        post(move || {
            let count = count.clone();
            async move {
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error":{"code":"request_too_small"}})),
                )
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let account: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter":"openai_compatible","base_url":base,"api_key":"fixture-token",
        "call_flow":{"call_adapter":"openai","fingerprint_adapter":"auto","special_adapter":"none"}
    }))
    .unwrap();
    let result = discover_with_account(
        &base,
        "fixture-token",
        &["gpt-fixture".into()],
        Some(&account),
    )
    .await
    .unwrap_err();
    assert!(result.to_string().contains("request_too_small"));
    assert!(tally.load(std::sync::atomic::Ordering::Relaxed) <= 4);
    server.abort();
    let _ = server.await;
}
