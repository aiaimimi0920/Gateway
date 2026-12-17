//! Regression contract for OpenAI `/v1/chat/completions` -> `gemini_api_compatible`
//! (`gemini-api`) bridging when callers send `reasoning_effort` and OpenAI-only options.

use axum::{
    body::Body,
    extract::State as AxumState,
    http::{Method, Request, StatusCode},
    routing::post,
    Json, Router,
};
use http_body_util::BodyExt;
use neuro_gateway::{
    config::GatewayStorageMode, http::router::build_router, routing::config::RouteConfigYaml,
};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

#[path = "../../console_contract_support/mod.rs"]
mod support;

#[derive(Default)]
struct CapturedGeminiState {
    requests: Mutex<Vec<(String, Value)>>,
}

async fn mock_gemini_stream_generate(
    AxumState(captured): AxumState<Arc<CapturedGeminiState>>,
    axum::extract::Path(action): axum::extract::Path<String>,
    Json(body): Json<Value>,
) -> axum::response::Response {
    // Reproduce Google's strict Protobuf-JSON rejection of unknown top-level fields.
    if let Some(obj) = body.as_object() {
        for key in obj.keys() {
            if !matches!(
                key.as_str(),
                "contents"
                    | "tools"
                    | "toolConfig"
                    | "tool_config"
                    | "safetySettings"
                    | "safety_settings"
                    | "systemInstruction"
                    | "system_instruction"
                    | "generationConfig"
                    | "generation_config"
                    | "cachedContent"
                    | "cached_content"
                    | "labels"
            ) {
                return axum::response::IntoResponse::into_response((
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": {
                            "code": 400,
                            "message": format!("Invalid JSON payload received. Unknown name \"{key}\": Cannot find field."),
                            "status": "INVALID_ARGUMENT"
                        }
                    })),
                ));
            }
        }
    }

    captured.requests.lock().push((action, body));
    let chunk = json!({
        "candidates": [{
            "content": {"role": "model", "parts": [{"text": "flash-lite-ok"}]},
            "finishReason": "STOP",
            "index": 0
        }],
        "usageMetadata": {
            "promptTokenCount": 1850,
            "candidatesTokenCount": 460,
            "totalTokenCount": 2310
        }
    });
    axum::response::Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/event-stream")
        .body(Body::from(format!("data: {chunk}\r\n\r\n")))
        .unwrap()
}

#[tokio::test]
async fn openai_chat_with_reasoning_effort_succeeds_against_strict_gemini_api_upstream() {
    let captured = Arc::new(CapturedGeminiState::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mock_app = Router::new()
        .route("/v1beta/models/*action", post(mock_gemini_stream_generate))
        .with_state(Arc::clone(&captured));
    let _server = tokio::spawn(async move {
        axum::serve(listener, mock_app).await.unwrap();
    });

    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let dir =
        std::env::temp_dir().join(format!("gateway-gemini-reasoning-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let _cleanup = Cleanup(dir.clone());

    let doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [{
            "id": "gemini-api",
            "preset": "gemini-api",
            "base_url": format!("http://{addr}/v1beta"),
            "supported_models": ["gemini-flash-lite-latest", "gemini-2.5-flash"],
            "credentials": [{"id": "gemini-api-1", "api_key": "AIzaSy-strict-proto-mock"}]
        }],
        "model_routes": []
    }))
    .unwrap();

    let mut config = support::test_config();
    config.storage_mode = GatewayStorageMode::Local;
    config.upstream_timeout_secs = 10;
    config.console.state_dir = dir.join("state");
    config.console.routes_file = dir.join("routes.yaml");
    std::fs::write(
        &config.console.routes_file,
        serde_yaml::to_string(&doc).unwrap(),
    )
    .unwrap();
    let state = Box::pin(neuro_gateway::runtime::build_app_state(config))
        .await
        .unwrap();

    let key_resp = build_router(Arc::clone(&state))
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/internal/gateway/access/keys")
                .header("x-management-token", support::MANAGEMENT_TOKEN)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "ownerType": "user",
                        "ownerId": "fixture",
                        "resolvedProjectId": "local",
                        "resolvedTenantId": "local",
                        "keyKind": "normal",
                        "publicKeyPrefix": "sk-gw",
                        "displayName": "gemini-reasoning-test"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(key_resp.status(), StatusCode::OK);
    let gw_key = support::parse_json(key_resp).await["token"]
        .as_str()
        .unwrap()
        .to_string();

    for (model, effort, stream) in [
        ("gemini-flash-lite-latest", "low", false),
        ("gemini-flash-lite-latest", "high", true),
        ("gemini-2.5-flash", "medium", false),
    ] {
        let resp = Box::pin(
            build_router(Arc::clone(&state)).oneshot(
                Request::post("/v1/chat/completions")
                    .header("authorization", format!("Bearer {gw_key}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "model": model,
                            "stream": stream,
                            "reasoning_effort": effort,
                            "stream_options": {"include_usage": true},
                            "parallel_tool_calls": true,
                            "store": false,
                            "messages": [{"role": "user", "content": "ping"}]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{model} stream={stream}");
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("flash-lite-ok"), "{text}");
    }

    let reqs = captured.requests.lock();
    assert_eq!(reqs.len(), 3);
    assert_eq!(
        reqs[0].1["generationConfig"]["thinkingConfig"]["thinkingLevel"],
        "LOW"
    );
    assert_eq!(
        reqs[1].1["generationConfig"]["thinkingConfig"]["thinkingLevel"],
        "HIGH"
    );
    assert_eq!(
        reqs[2].1["generationConfig"]["thinkingConfig"]["thinkingBudget"],
        8192
    );
}
