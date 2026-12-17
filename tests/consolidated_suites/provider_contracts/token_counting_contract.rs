//! Protocol and wire-fidelity contracts for Gemini `:countTokens` (`/v1beta` & `/v1`)
//! and Claude `POST /v1/messages/count_tokens`.

use axum::{
    body::Body,
    extract::State as AxumState,
    http::{HeaderMap, Method, Request, StatusCode},
    routing::post,
    Json, Router,
};
use neuro_gateway::{
    config::GatewayStorageMode,
    http::router::build_router,
    protocol::token_counting,
    routing::{candidate::ProviderAccountPayload, config::RouteConfigYaml},
};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tower::ServiceExt;

#[path = "../../console_contract_support/mod.rs"]
mod support;

const GEMINI_PROVIDER_KEY: &str = "AIzaSy-upstream-gemini-exact-count";
const ANTHROPIC_PROVIDER_KEY: &str = "sk-ant-upstream-claude-exact-count";

#[derive(Default)]
struct CapturedUpstreamState {
    gemini_count_bodies: Mutex<Vec<Value>>,
    gemini_count_headers: Mutex<Vec<HeaderMap>>,
    gemini_generate_hits: AtomicUsize,
    anthropic_count_bodies: Mutex<Vec<Value>>,
    anthropic_count_headers: Mutex<Vec<HeaderMap>>,
    anthropic_messages_hits: AtomicUsize,
}

async fn mock_gemini_action(
    AxumState(captured): AxumState<Arc<CapturedUpstreamState>>,
    axum::extract::Path(action): axum::extract::Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if action.ends_with(":countTokens") {
        captured.gemini_count_headers.lock().push(headers);
        captured.gemini_count_bodies.lock().push(body);
        (
            StatusCode::OK,
            Json(json!({
                "totalTokens": 187,
                "cachedContentTokenCount": 32,
                "promptTokensDetails": [
                    {"modality": "TEXT", "tokenCount": 120},
                    {"modality": "IMAGE", "tokenCount": 67}
                ]
            })),
        )
    } else {
        captured.gemini_generate_hits.fetch_add(1, Ordering::SeqCst);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": {"message": "unexpected generation"}})),
        )
    }
}

async fn mock_anthropic_count_tokens(
    AxumState(captured): AxumState<Arc<CapturedUpstreamState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    captured.anthropic_count_headers.lock().push(headers);
    captured.anthropic_count_bodies.lock().push(body);
    (StatusCode::OK, Json(json!({ "input_tokens": 342 })))
}

async fn mock_anthropic_messages(
    AxumState(captured): AxumState<Arc<CapturedUpstreamState>>,
) -> (StatusCode, Json<Value>) {
    captured
        .anthropic_messages_hits
        .fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error": {"message": "unexpected generation"}})),
    )
}

#[tokio::test]
async fn gemini_and_claude_count_tokens_preserve_system_tools_history_multimodal_and_headers() {
    let captured = Arc::new(CapturedUpstreamState::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mock_app = Router::new()
        .route("/v1beta/models/*action", post(mock_gemini_action))
        .route(
            "/v1/messages/count_tokens",
            post(mock_anthropic_count_tokens),
        )
        .route("/v1/messages", post(mock_anthropic_messages))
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
    let dir = std::env::temp_dir().join(format!("gateway-token-count-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let _cleanup = Cleanup(dir.clone());
    let doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [
            {
                "id": "gemini-upstream",
                "adapter": "gemini_api_compatible",
                "protocol_family": "gemini",
                "base_url": format!("http://{addr}/v1beta"),
                "supported_models": ["gemini-2.5-flash"],
                "credentials": [{"id": "gem-1", "api_key": GEMINI_PROVIDER_KEY}]
            },
            {
                "id": "claude-upstream",
                "adapter": "anthropic_compatible",
                "protocol_family": "anthropic",
                "base_url": format!("http://{addr}"),
                "headers": {"anthropic-beta": "prompt-caching-2024-07-31"},
                "supported_models": ["claude-sonnet-4-6"],
                "credentials": [{"id": "ant-1", "api_key": ANTHROPIC_PROVIDER_KEY}]
            }
        ],
        "aliases": {
            "gem-alias": "gemini-2.5-flash",
            "claude-alias": "claude-sonnet-4-6"
        },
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

    let issue_resp = build_router(Arc::clone(&state))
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
                        "displayName": "count-test"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(issue_resp.status(), StatusCode::OK);
    let gw_key = support::parse_json(issue_resp).await["token"]
        .as_str()
        .unwrap()
        .to_string();

    // 1. Gemini /v1beta and /v1 :countTokens with systemInstruction, tools, history, inlineData & fileData
    let gemini_payload = json!({
        "systemInstruction": {"parts": [{"text": "You are a precise code reviewer."}]},
        "tools": [{
            "functionDeclarations": [{
                "name": "read_file",
                "description": "Read source file",
                "parameters": {"type": "object", "properties": {"path": {"type": "string"}}}
            }]
        }],
        "toolConfig": {"functionCallingConfig": {"mode": "AUTO"}},
        "contents": [
            {
                "role": "user",
                "parts": [
                    {"text": "Inspect this screenshot and manual"},
                    {"inlineData": {"mimeType": "image/png", "data": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="}},
                    {"fileData": {"mimeType": "application/pdf", "fileUri": "https://example.com/spec.pdf"}}
                ]
            },
            {
                "role": "model",
                "parts": [{"functionCall": {"name": "read_file", "args": {"path": "src/main.rs"}}}]
            },
            {
                "role": "user",
                "parts": [{"functionResponse": {"name": "read_file", "response": {"content": "fn main() {}"}}}]
            }
        ]
    });

    for path in [
        "/v1beta/models/gem-alias:countTokens",
        "/v1/models/gem-alias:countTokens",
    ] {
        let resp = Box::pin(
            build_router(Arc::clone(&state)).oneshot(
                Request::post(path)
                    .header("x-goog-api-key", &gw_key)
                    .header("content-type", "application/json")
                    .body(Body::from(gemini_payload.to_string()))
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{path}");
        let body = support::parse_json(resp).await;
        assert_eq!(body["totalTokens"], 187);
        assert_eq!(body["cachedContentTokenCount"], 32);
        assert_eq!(body["promptTokensDetails"][1]["modality"], "IMAGE");
    }

    assert_eq!(captured.gemini_generate_hits.load(Ordering::SeqCst), 0);
    {
        let bodies = captured.gemini_count_bodies.lock();
        assert_eq!(bodies.len(), 2);
        let wrapped = &bodies[0]["generateContentRequest"];
        assert_eq!(wrapped["model"], "models/gemini-2.5-flash");
        assert_eq!(
            wrapped["systemInstruction"]["parts"][0]["text"],
            "You are a precise code reviewer."
        );
        assert_eq!(
            wrapped["tools"][0]["functionDeclarations"][0]["name"],
            "read_file"
        );
        assert_eq!(
            wrapped["contents"][0]["parts"][1]["inlineData"]["mimeType"],
            "image/png"
        );
        assert_eq!(
            wrapped["contents"][0]["parts"][2]["fileData"]["mimeType"],
            "application/pdf"
        );
        let hdrs = captured.gemini_count_headers.lock();
        assert_eq!(hdrs[0]["x-goog-api-key"], GEMINI_PROVIDER_KEY);
    }

    // 2. Claude POST /v1/messages/count_tokens with system, tools, thinking, image, PDF & beta negotiation
    let claude_payload = json!({
        "model": "claude-alias",
        "system": [
            {"type": "text", "text": "Follow repository standards.", "cache_control": {"type": "ephemeral"}}
        ],
        "thinking": {"type": "enabled", "budget_tokens": 2048},
        "tools": [{
            "name": "grep_code",
            "description": "Search workspace",
            "input_schema": {"type": "object", "properties": {"pattern": {"type": "string"}}}
        }],
        "tool_choice": {"type": "auto"},
        "messages": [
            {
                "role": "user",
                "content": [
                    {"type": "text", "text": "Count tokens for this image and PDF"},
                    {
                        "type": "image",
                        "source": {
                            "type": "base64",
                            "media_type": "image/png",
                            "data": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
                        }
                    },
                    {
                        "type": "document",
                        "source": {
                            "type": "base64",
                            "media_type": "application/pdf",
                            "data": "JVBERi0xLjQK"
                        }
                    }
                ]
            },
            {
                "role": "assistant",
                "content": [
                    {"type": "tool_use", "id": "toolu_01", "name": "grep_code", "input": {"pattern": "count_tokens"}}
                ]
            },
            {
                "role": "user",
                "content": [
                    {"type": "tool_result", "tool_use_id": "toolu_01", "content": "src/http/routes/messages.rs"}
                ]
            }
        ]
    });

    let claude_resp = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::post("/v1/messages/count_tokens?beta=pdfs-2024-09-25")
                .header("x-api-key", &gw_key)
                .header("anthropic-version", "2023-06-01")
                .header("anthropic-beta", "token-counting-2024-11-01")
                .header("x-claude-code-session-id", "sess-count-01")
                .header("content-type", "application/json")
                .body(Body::from(claude_payload.to_string()))
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert_eq!(claude_resp.status(), StatusCode::OK);
    assert_eq!(support::parse_json(claude_resp).await["input_tokens"], 342);
    assert_eq!(captured.anthropic_messages_hits.load(Ordering::SeqCst), 0);

    let ant_bodies = captured.anthropic_count_bodies.lock();
    assert_eq!(ant_bodies.len(), 1);
    let sent = &ant_bodies[0];
    assert_eq!(sent["model"], "claude-sonnet-4-6");
    assert!(
        sent.get("max_tokens").is_none(),
        "must not inject max_tokens"
    );
    assert!(sent.get("stream").is_none(), "must not inject stream");
    assert!(sent.get("metadata").is_none(), "must not inject metadata");
    assert_eq!(sent["thinking"]["budget_tokens"], 2048);
    assert_eq!(sent["tools"][0]["name"], "grep_code");
    assert_eq!(sent["messages"][0]["content"][1]["type"], "image");
    assert_eq!(sent["messages"][0]["content"][2]["type"], "document");

    let ant_hdrs = captured.anthropic_count_headers.lock();
    assert_eq!(ant_hdrs[0]["x-api-key"], ANTHROPIC_PROVIDER_KEY);
    assert_eq!(ant_hdrs[0]["anthropic-version"], "2023-06-01");
    let beta_str = ant_hdrs[0]["anthropic-beta"].to_str().unwrap();
    assert!(beta_str.contains("prompt-caching-2024-07-31"), "{beta_str}");
    assert!(beta_str.contains("token-counting-2024-11-01"), "{beta_str}");
    assert!(beta_str.contains("pdfs-2024-09-25"), "{beta_str}");
    drop(ant_hdrs);
    drop(ant_bodies);

    // 3. Compatibility alias /v1/new-api/messages/count_tokens & audit verification
    let compat_resp = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::post("/v1/new-api/messages/count_tokens")
                .header("authorization", format!("Bearer {gw_key}"))
                .header("content-type", "application/json")
                .body(Body::from(claude_payload.to_string()))
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert_eq!(compat_resp.status(), StatusCode::OK);
    assert_eq!(support::parse_json(compat_resp).await["input_tokens"], 342);

    let audits_resp = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::get("/v1/internal/gateway/requests?limit=10")
                .header("x-management-token", support::MANAGEMENT_TOKEN)
                .body(Body::empty())
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert_eq!(audits_resp.status(), StatusCode::OK);
    let audits_json = support::parse_json(audits_resp).await;
    let items = audits_json["requests"]
        .as_array()
        .expect("audit requests array");
    assert_eq!(items.len(), 4);
    for item in items {
        assert_eq!(item["status"], "completed");
        assert!(item["promptTokens"].is_null(), "{item}");
        assert!(item["completionTokens"].is_null(), "{item}");
        assert!(item["totalTokens"].is_null(), "{item}");
        assert!(
            matches!(
                item["routeTrace"]["tokenCountOperation"].as_str(),
                Some("gemini_count_tokens" | "anthropic_count_tokens")
            ),
            "{item}"
        );
    }
}

#[test]
fn vertex_express_count_tokens_plan_unwraps_generate_content_request_to_top_level() {
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter": "gemini_api_compatible",
        "base_url": "https://aiplatform.googleapis.com/v1/publishers/google",
        "api_key": "AQ.vertex-express-test-key",
        "auth_mode": "vertex_express_api_key",
        "auth_header_name": "x-goog-api-key"
    }))
    .unwrap();
    if !cfg!(feature = "line-google-agent-platform-official") {
        assert!(!token_counting::gemini::supports_candidate(&payload));
        return;
    }
    assert!(token_counting::gemini::supports_candidate(&payload));

    let wrapped = json!({
        "generateContentRequest": {
            "model": "models/public-alias",
            "systemInstruction": {"parts": [{"text": "Vertex system"}]},
            "tools": [{"functionDeclarations": [{"name": "ping"}]}],
            "contents": [{"role": "user", "parts": [{"text": "hello vertex"}]}]
        }
    });
    let plan =
        token_counting::gemini::build_upstream_plan(&payload, &wrapped, "gemini-2.5-pro").unwrap();
    assert_eq!(
        plan.url,
        "https://aiplatform.googleapis.com/v1/publishers/google/models/gemini-2.5-pro:countTokens"
    );
    let body = plan.body.unwrap();
    assert!(body.get("generateContentRequest").is_none());
    assert!(body.get("model").is_none());
    assert_eq!(
        body["systemInstruction"]["parts"][0]["text"],
        "Vertex system"
    );
    assert_eq!(body["tools"][0]["functionDeclarations"][0]["name"], "ping");
    assert_eq!(body["contents"][0]["parts"][0]["text"], "hello vertex");
}
