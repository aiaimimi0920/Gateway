//! Security, error-sanitization, incompatible-upstream zero-send, and
//! zero-quota-deduction contracts for Gemini & Claude token counting.

use axum::{
    body::Body,
    extract::State as AxumState,
    http::{Method, Request, StatusCode},
    routing::post,
    Json, Router,
};
use neuro_gateway::{
    access_balance::AccessBalanceStore, config::GatewayStorageMode,
    db::AccessKeyBalanceAdjustInput, http::router::build_router, routing::config::RouteConfigYaml,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tower::ServiceExt;

#[path = "../../console_contract_support/mod.rs"]
mod support;

const SECRET_OPENAI_KEY: &str = "sk-proj-NEVER-LEAK-OPENAI-8811";
const SECRET_BAD_CLAUDE_KEY: &str = "sk-ant-NEVER-LEAK-BROKEN-7722";
const SECRET_GEMINI_KEY: &str = "AIzaSy-NEVER-LEAK-GEMINI-6633";

#[derive(Default)]
struct GuardUpstream {
    openai_hits: AtomicUsize,
    gemini_count_hits: AtomicUsize,
    broken_claude_hits: AtomicUsize,
    good_claude_hits: AtomicUsize,
}

async fn reject_if_called_openai(
    AxumState(guard): AxumState<Arc<GuardUpstream>>,
) -> (StatusCode, Json<Value>) {
    guard.openai_hits.fetch_add(1, Ordering::SeqCst);
    (StatusCode::OK, Json(json!({"choices": []})))
}

async fn mock_good_gemini_count(
    AxumState(guard): AxumState<Arc<GuardUpstream>>,
) -> (StatusCode, Json<Value>) {
    guard.gemini_count_hits.fetch_add(1, Ordering::SeqCst);
    (StatusCode::OK, Json(json!({"totalTokens": 29})))
}

async fn mock_broken_claude_auth(
    AxumState(guard): AxumState<Arc<GuardUpstream>>,
) -> (StatusCode, Json<Value>) {
    guard.broken_claude_hits.fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({
            "type": "error",
            "error": {
                "type": "authentication_error",
                "message": format!("invalid x-api-key {SECRET_BAD_CLAUDE_KEY}")
            }
        })),
    )
}

async fn mock_good_claude_count(
    AxumState(guard): AxumState<Arc<GuardUpstream>>,
) -> (StatusCode, Json<Value>) {
    guard.good_claude_hits.fetch_add(1, Ordering::SeqCst);
    (StatusCode::OK, Json(json!({"input_tokens": 51})))
}

#[tokio::test]
async fn count_tokens_enforces_permissions_rejects_incompatible_upstreams_and_preserves_balances() {
    let guard = Arc::new(GuardUpstream::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = Router::new()
        .route("/openai/v1/chat/completions", post(reject_if_called_openai))
        .route(
            "/gemini/v1beta/models/*action",
            post(mock_good_gemini_count),
        )
        .route(
            "/broken-claude/v1/messages/count_tokens",
            post(mock_broken_claude_auth),
        )
        .route(
            "/good-claude/v1/messages/count_tokens",
            post(mock_good_claude_count),
        )
        .with_state(Arc::clone(&guard));
    let _server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let dir =
        std::env::temp_dir().join(format!("gateway-token-count-sec-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let _cleanup = Cleanup(dir.clone());
    let doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [
            {
                "id": "openai-only-provider",
                "adapter": "openai_compatible",
                "protocol_family": "openai",
                "base_url": format!("http://{addr}/openai/v1"),
                "supported_models": ["gpt-5.4", "claude-bridged-only", "gemini-bridged-only"],
                "credentials": [{"id": "oa-1", "api_key": SECRET_OPENAI_KEY}]
            },
            {
                "id": "gemini-native-provider",
                "adapter": "gemini_api_compatible",
                "protocol_family": "gemini",
                "base_url": format!("http://{addr}/gemini/v1beta"),
                "supported_models": ["gemini-2.5-flash"],
                "credentials": [{"id": "gem-1", "api_key": SECRET_GEMINI_KEY}]
            },
            {
                "id": "broken-claude-provider",
                "adapter": "anthropic_compatible",
                "protocol_family": "anthropic",
                "base_url": format!("http://{addr}/broken-claude"),
                "supported_models": ["claude-broken-only"],
                "credentials": [{"id": "bad-ant-1", "api_key": SECRET_BAD_CLAUDE_KEY}]
            },
            {
                "id": "good-claude-provider",
                "adapter": "anthropic_compatible",
                "protocol_family": "anthropic",
                "base_url": format!("http://{addr}/good-claude"),
                "supported_models": ["claude-sonnet-4-6"],
                "credentials": [{"id": "good-ant-1", "api_key": "sk-ant-good"}]
            }
        ],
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

    let create_key = |name: &str, metadata: Value| {
        let state = Arc::clone(&state);
        let name = name.to_string();
        async move {
            let resp = build_router(state)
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
                                "displayName": name,
                                "metadata": metadata
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let parsed = support::parse_json(resp).await;
            let id = parsed["id"]
                .as_str()
                .or_else(|| parsed["key"]["id"].as_str())
                .unwrap()
                .to_string();
            let plain = parsed["token"]
                .as_str()
                .or_else(|| parsed["plainKey"].as_str())
                .unwrap()
                .to_string();
            (id, plain)
        }
    };

    let (token_key_id, token_key) = create_key(
        "scoped-prepaid",
        json!({
            "models": [
                "gemini-2.5-flash",
                "gemini-bridged-only",
                "claude-sonnet-4-6",
                "claude-bridged-only",
                "claude-broken-only"
            ]
        }),
    )
    .await;
    let (msg_key_id, msg_key) = create_key("msg-prepaid", json!({})).await;
    let (empty_key_id, empty_key) = create_key("exhausted-prepaid", json!({})).await;

    // Seed prepaid balances
    let store = AccessBalanceStore::from_state(&state).unwrap();
    store
        .adjust(
            &token_key_id,
            AccessKeyBalanceAdjustInput {
                balance_mode: Some("token_prepaid".into()),
                total_tokens: Some(50),
                remaining_tokens: Some(50),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    store
        .adjust(
            &msg_key_id,
            AccessKeyBalanceAdjustInput {
                balance_mode: Some("message_prepaid".into()),
                total_messages: Some(3),
                remaining_messages: Some(3),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    store
        .adjust(
            &empty_key_id,
            AccessKeyBalanceAdjustInput {
                balance_mode: Some("token_prepaid".into()),
                total_tokens: Some(10),
                remaining_tokens: Some(0),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    // 1. Missing / wrong credentials -> 401
    for (uri, header_name) in [
        (
            "/v1beta/models/gemini-2.5-flash:countTokens",
            "x-goog-api-key",
        ),
        ("/v1/messages/count_tokens", "x-api-key"),
    ] {
        let unauth = Box::pin(
            build_router(Arc::clone(&state)).oneshot(
                Request::post(uri)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"model": "claude-sonnet-4-6", "messages": [{"role": "user", "content": "hi"}], "contents": [{"parts": [{"text": "hi"}]}]}).to_string(),
                    ))
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED, "{uri}");

        let wrong = Box::pin(
            build_router(Arc::clone(&state)).oneshot(
                Request::post(uri)
                    .header(header_name, "invalid-key")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"model": "claude-sonnet-4-6", "messages": [{"role": "user", "content": "hi"}], "contents": [{"parts": [{"text": "hi"}]}]}).to_string(),
                    ))
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED, "{uri}");
    }

    // 2. Invisible model (gpt-5.4 is excluded from token_key's allowed models) -> 403/404
    let denied_model = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::post("/v1/messages/count_tokens")
                .header("x-api-key", &token_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"model": "gpt-5.4", "messages": [{"role": "user", "content": "hi"}]})
                        .to_string(),
                ))
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert!(
        matches!(
            denied_model.status(),
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
        ),
        "unexpected status: {}",
        denied_model.status()
    );

    // 3. Incompatible OpenAI-bridged upstream -> 400 token_counting_not_supported, ZERO upstream calls
    let incompatible_gemini = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::post("/v1beta/models/gemini-bridged-only:countTokens")
                .header("x-goog-api-key", &token_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"contents": [{"role": "user", "parts": [{"text": "hi"}]}]}).to_string(),
                ))
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert_eq!(incompatible_gemini.status(), StatusCode::BAD_REQUEST);
    let inc_gem_body = support::parse_json(incompatible_gemini).await;
    assert_eq!(
        inc_gem_body["error"]["code"],
        "token_counting_not_supported"
    );

    let incompatible_claude = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::post("/v1/messages/count_tokens")
                .header("x-api-key", &token_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"model": "claude-bridged-only", "messages": [{"role": "user", "content": "hi"}]})
                        .to_string(),
                ))
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert_eq!(incompatible_claude.status(), StatusCode::BAD_REQUEST);
    let inc_ant_body = support::parse_json(incompatible_claude).await;
    assert_eq!(
        inc_ant_body["error"]["code"],
        "token_counting_not_supported"
    );
    assert_eq!(
        guard.openai_hits.load(Ordering::SeqCst),
        0,
        "must never send generation or wrong-upstream probe"
    );

    // 4. Upstream provider 401 is mapped to 502 and never leaks provider key or internal provider ID
    let upstream_auth_err = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::post("/v1/messages/count_tokens")
                .header("x-api-key", &token_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"model": "claude-broken-only", "messages": [{"role": "user", "content": "hi"}]})
                        .to_string(),
                ))
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert_eq!(upstream_auth_err.status(), StatusCode::BAD_GATEWAY);
    assert_eq!(guard.broken_claude_hits.load(Ordering::SeqCst), 1);
    let err_json = support::parse_json(upstream_auth_err).await;
    assert_eq!(err_json["error"]["code"], "upstream_authentication_failed");
    let serialized = serde_json::to_string(&err_json).unwrap();
    assert!(!serialized.contains(SECRET_BAD_CLAUDE_KEY), "{serialized}");
    assert!(
        !serialized.contains("broken-claude-provider"),
        "{serialized}"
    );
    assert!(err_json["error"].get("provider").is_none());

    // 5. Exhausted prepaid key is rejected with 429; active prepaid keys lose ZERO tokens/messages
    let exhausted_resp = Box::pin(
        build_router(Arc::clone(&state)).oneshot(
            Request::post("/v1/messages/count_tokens")
                .header("x-api-key", &empty_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"model": "claude-sonnet-4-6", "messages": [{"role": "user", "content": "hi"}]})
                        .to_string(),
                ))
                .unwrap(),
        ),
    )
    .await
    .unwrap();
    assert_eq!(exhausted_resp.status(), StatusCode::TOO_MANY_REQUESTS);

    for key in [&token_key, &msg_key] {
        let g = Box::pin(
            build_router(Arc::clone(&state)).oneshot(
                Request::post("/v1beta/models/gemini-2.5-flash:countTokens")
                    .header("x-goog-api-key", key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"contents": [{"role": "user", "parts": [{"text": "count me"}]}]})
                            .to_string(),
                    ))
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(g.status(), StatusCode::OK);

        let c = Box::pin(
            build_router(Arc::clone(&state)).oneshot(
                Request::post("/v1/messages/count_tokens")
                    .header("x-api-key", key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"model": "claude-sonnet-4-6", "messages": [{"role": "user", "content": "count me"}]})
                            .to_string(),
                    ))
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(c.status(), StatusCode::OK);
    }

    assert_eq!(guard.gemini_count_hits.load(Ordering::SeqCst), 2);
    assert_eq!(guard.good_claude_hits.load(Ordering::SeqCst), 2);
    assert_eq!(
        store
            .get(&token_key_id)
            .await
            .unwrap()
            .unwrap()
            .remaining_tokens,
        Some(50),
        "token_prepaid balance must remain untouched by token counting"
    );
    assert_eq!(
        store
            .get(&msg_key_id)
            .await
            .unwrap()
            .unwrap()
            .remaining_messages,
        Some(3),
        "message_prepaid balance must remain untouched by token counting"
    );
}
