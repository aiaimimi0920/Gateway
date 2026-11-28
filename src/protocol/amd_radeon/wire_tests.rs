//! Full-router wire contract tests for AMD Radeon Token Factory (`rc-...`).
use super::*;
use crate::{access_balance::AccessBalanceStore, db, http::router::build_router, state::AppState};
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Request, StatusCode},
    response::Response,
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tower::ServiceExt;

#[path = "../../../tests/console_contract_support/mod.rs"]
mod support;

const PUBLIC_MODEL: &str = "amd-chat";
const UPSTREAM_MODEL: &str = "DeepSeek-V4-Flash";
const KEY: &str = "rc-0123456789abcdef0123456789abcdef0123456789abcdef";

type RecordedCall = (String, String, HeaderMap, Value);

#[derive(Clone)]
struct MockState {
    calls: Arc<Mutex<Vec<RecordedCall>>>,
    handler: Arc<dyn Fn(&str, &Value) -> (u16, &'static str, Vec<u8>) + Send + Sync>,
}

struct MockPeer {
    origin: String,
    calls: Arc<Mutex<Vec<RecordedCall>>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl MockPeer {
    async fn start(
        handler: impl Fn(&str, &Value) -> (u16, &'static str, Vec<u8>) + Send + Sync + 'static,
    ) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let app = Router::new().fallback(handle_mock).with_state(MockState {
            calls: calls.clone(),
            handler: Arc::new(handler),
        });
        let task = Some(tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap()
        }));
        Self {
            origin,
            calls,
            task,
        }
    }

    fn client(&self) -> rquest::Client {
        rquest::Client::builder()
            .no_proxy()
            .proxy(rquest::Proxy::all(&self.origin).unwrap())
            .timeout(Duration::from_secs(5))
            .redirect(rquest::redirect::Policy::none())
            .build()
            .unwrap()
    }

    async fn stop(mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
            let _ = task.await;
        }
    }
}

async fn handle_mock(State(state): State<MockState>, request: Request<Body>) -> Response {
    let (parts, body) = request.into_parts();
    let bytes = axum::body::to_bytes(body, 256 * 1024).await.unwrap();
    let raw: Value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    let path = parts.uri.path_and_query().unwrap().to_string();
    state.calls.lock().unwrap().push((
        parts.method.to_string(),
        path.clone(),
        parts.headers,
        raw.clone(),
    ));
    let (status, content_type, reply) = (state.handler)(&path, &raw);
    let mut builder = Response::builder()
        .status(status)
        .header("content-type", content_type);
    if status == 429 {
        builder = builder.header("retry-after", "7");
    }
    builder.body(Body::from(reply)).unwrap()
}

struct Fixture {
    state: Arc<AppState>,
    token: String,
    key_id: String,
}

impl Fixture {
    async fn new(peer: &MockPeer) -> Self {
        let doc = json!({
            "providers": [{
                "id": "amd-radeon",
                "preset": PRESET,
                "base_url": BASE,
                "explicit_credentials_only": true,
                "request_wait": {"mode": "disabled"},
                "supported_models": [PUBLIC_MODEL],
                "model_map": {PUBLIC_MODEL: UPSTREAM_MODEL},
                "credentials": [{"id": "rc-acc", "api_key": KEY, "supported_models": [PUBLIC_MODEL]}]
            }],
            "model_routes": [{"pattern": PUBLIC_MODEL, "provider_ids": ["amd-radeon"], "priority": 10, "enabled": true}]
        });
        let root = std::env::temp_dir().join(format!("amd-radeon-wire-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut config = support::test_config();
        config.storage_mode = crate::config::GatewayStorageMode::Local;
        config.gateway_api_key = None;
        config.gateway_api_key_secret = None;
        config.console.management_ui_enabled = false;
        config.console.state_dir = root.join("state");
        config.console.routes_file = root.join("routes.yaml");
        config.upstream_timeout_secs = 5;
        std::fs::write(
            &config.console.routes_file,
            serde_yaml::to_string(&doc).unwrap(),
        )
        .unwrap();
        let mut state = Box::pin(crate::runtime::build_app_state(config))
            .await
            .unwrap();
        Arc::get_mut(&mut state).unwrap().upstream_client.http = peer.client();
        let (status, text) = post_json(
            &state,
            "/v1/internal/gateway/access/keys",
            support::MANAGEMENT_TOKEN,
            json!({
                "ownerType": "user", "ownerId": "fixture", "resolvedProjectId": "local",
                "resolvedTenantId": "local", "keyKind": "normal", "publicKeyPrefix": "sk-gw",
                "displayName": "AMD Radeon test", "metadata": {"models": [PUBLIC_MODEL]}
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let created: Value = serde_json::from_str(&text).unwrap();
        let key_id = created["id"].as_str().unwrap().to_owned();
        let token = created["token"].as_str().unwrap().to_owned();
        let (status, text) = post_json(
            &state,
            &format!("/v1/internal/gateway/access/keys/{key_id}/balances/adjust"),
            support::MANAGEMENT_TOKEN,
            json!({"balanceMode": "message_prepaid", "totalMessages": 20, "remainingMessages": 20}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{text}");
        Self {
            state,
            token,
            key_id,
        }
    }

    async fn call(&self, endpoint: &str, body: Value) -> (StatusCode, String) {
        let resp = build_router(self.state.clone())
            .oneshot(
                Request::post(format!("/v1/{endpoint}"))
                    .header("authorization", format!("Bearer {}", self.token))
                    .header("cookie", "foreign=leak")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    async fn remaining(&self) -> i64 {
        AccessBalanceStore::from_state(&self.state)
            .unwrap()
            .get(&self.key_id)
            .await
            .unwrap()
            .unwrap()
            .remaining_messages
            .unwrap()
    }

    async fn audits(&self, count: usize) -> Vec<db::GatewayRequestAuditView> {
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let rows = self
                    .state
                    .local_runtime
                    .as_ref()
                    .unwrap()
                    .list_audits(&db::RequestAuditFilters::default())
                    .await
                    .unwrap();
                if rows.len() == count
                    && rows
                        .iter()
                        .all(|r| !matches!(r.status.as_str(), "started" | "running"))
                {
                    return rows;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap()
    }

    async fn finish(self) {
        crate::runtime::mark_runtime_draining(&self.state, "amd_radeon_wire_finish");
        self.state.shutdown.request("amd_radeon_wire_finish");
        tokio::time::timeout(Duration::from_secs(3), async {
            while Arc::strong_count(&self.state) > 1 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        self.state.local_runtime.as_ref().unwrap().close().await;
        self.state
            .upstream_client
            .freebuff
            .shutdown(Duration::from_secs(1))
            .await
            .unwrap();
    }
}

async fn post_json(
    state: &Arc<AppState>,
    path: &str,
    token: &str,
    body: Value,
) -> (StatusCode, String) {
    let resp = build_router(state.clone())
        .oneshot(
            Request::post(path)
                .header("authorization", format!("Bearer {token}"))
                .header("x-management-token", token)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn amd_radeon_chat_responses_bridge_and_messages_wire_roundtrip() {
    Box::pin(async {
        let peer = MockPeer::start(|path, raw| {
            if path.ends_with("/chat/completions") {
                if raw["stream"] == true {
                    let sse = concat!(
                        "data: {\"id\":\"c1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"SSE OK\"},\"finish_reason\":null}]}\n\n",
                        "data: {\"id\":\"c1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":2,\"total_tokens\":5}}\n\n",
                        "data: [DONE]\n\n"
                    );
                    return (200, "text/event-stream", sse.as_bytes().to_vec());
                }
                let body = if raw.get("tools").is_some() {
                    json!({
                        "id": "c_tool", "model": UPSTREAM_MODEL,
                        "choices": [{"index": 0, "message": {"role": "assistant", "content": null, "tool_calls": [
                            {"id": "call_1", "type": "function", "function": {"name": "lookup", "arguments": "{}"}}
                        ]}, "finish_reason": "tool_calls"}],
                        "usage": {"prompt_tokens": 4, "completion_tokens": 2, "total_tokens": 6}
                    })
                } else {
                    json!({
                        "id": "c_json", "model": UPSTREAM_MODEL,
                        "choices": [{"index": 0, "message": {"role": "assistant", "content": "OK", "reasoning": "step"}, "finish_reason": "stop"}],
                        "usage": {"prompt_tokens": 3, "completion_tokens": 2, "total_tokens": 5}
                    })
                };
                return (200, "application/json", body.to_string().into_bytes());
            }
            if path.ends_with("/messages") {
                if raw["stream"] == true {
                    let sse = [
                        json!({"type":"message_start","message":{"id":"m1","type":"message","role":"assistant","model":UPSTREAM_MODEL,"content":[],"usage":{"input_tokens":5,"output_tokens":0}}}),
                        json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}}),
                        json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"thought"}}),
                        json!({"type":"content_block_stop","index":0}),
                        json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
                        json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"MSG SSE"}}),
                        json!({"type":"content_block_stop","index":1}),
                        json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":4}}),
                        json!({"type":"message_stop"}),
                    ].into_iter().map(|v| format!("event: {}\ndata: {v}\n\n", v["type"].as_str().unwrap())).collect::<String>();
                    return (200, "text/event-stream", sse.into_bytes());
                }
                let body = json!({
                    "id": "m_json", "type": "message", "role": "assistant", "model": UPSTREAM_MODEL,
                    "content": [{"type": "thinking", "thinking": "t"}, {"type": "text", "text": "MSG OK"}],
                    "stop_reason": "end_turn", "usage": {"input_tokens": 5, "output_tokens": 4}
                });
                return (200, "application/json", body.to_string().into_bytes());
            }
            (404, "application/json", b"{}".to_vec())
        })
        .await;

        let fixture = Box::pin(Fixture::new(&peer)).await;
        test_support::origin(peer.origin.clone(), async {
            // 1. Chat JSON (reasoning preserved) + Chat tool + Chat SSE
            let (s, t) = fixture.call("chat/completions", json!({"model": PUBLIC_MODEL, "messages": [{"role": "user", "content": "hi"}]})).await;
            assert_eq!(s, StatusCode::OK, "{t}");
            let v: Value = serde_json::from_str(&t).unwrap();
            assert_eq!(v["choices"][0]["message"]["reasoning"], "step");
            assert_eq!(v["model"], PUBLIC_MODEL);

            let (s, t) = fixture.call("chat/completions", json!({
                "model": PUBLIC_MODEL, "messages": [{"role": "user", "content": "tool"}],
                "tools": [{"type": "function", "function": {"name": "lookup", "parameters": {"type": "object", "properties": {}}}}]
            })).await;
            assert_eq!(s, StatusCode::OK, "{t}");
            assert!(t.contains("lookup"));

            let (s, t) = fixture.call("chat/completions", json!({"model": PUBLIC_MODEL, "stream": true, "messages": [{"role": "user", "content": "hi"}]})).await;
            assert_eq!(s, StatusCode::OK, "{t}");
            assert!(t.contains("SSE OK") && t.contains("data: [DONE]"));

            // 2. Stateless Responses bridged to Chat Completions
            let (s, t) = fixture.call("responses", json!({"model": PUBLIC_MODEL, "input": "hi", "store": false})).await;
            assert_eq!(s, StatusCode::OK, "{t}");
            assert!(t.contains("OK"));

            // 3. Native Messages JSON + SSE (unsigned thinking allowed)
            let (s, t) = fixture.call("messages", json!({
                "model": PUBLIC_MODEL, "max_tokens": 64, "output_config": {"effort": "medium"},
                "messages": [{"role": "user", "content": "hi"}]
            })).await;
            assert_eq!(s, StatusCode::OK, "{t}");
            assert!(t.contains("MSG OK"));

            let (s, t) = fixture.call("messages", json!({
                "model": PUBLIC_MODEL, "max_tokens": 64, "stream": true,
                "messages": [{"role": "user", "content": "hi"}]
            })).await;
            assert_eq!(s, StatusCode::OK, "{t}");
            assert!(t.contains("MSG SSE") && t.contains("message_stop"));

            // 4. Zero-send 400 rejections on /v1/messages (peer call count must NOT increase!)
            let count_before = peer.calls.lock().unwrap().len();
            for bad_body in [
                json!({"model": PUBLIC_MODEL, "max_tokens": 64, "top_p": 0.9, "messages": [{"role": "user", "content": "hi"}]}),
                json!({"model": PUBLIC_MODEL, "max_tokens": 64, "top_k": 20, "messages": [{"role": "user", "content": "hi"}]}),
                json!({"model": PUBLIC_MODEL, "max_tokens": 64, "stop_sequences": ["X"], "messages": [{"role": "user", "content": "hi"}]}),
                json!({"model": PUBLIC_MODEL, "max_tokens": 64, "thinking": {"type": "enabled", "budget_tokens": 1024}, "messages": [{"role": "user", "content": "hi"}]}),
            ] {
                let (s, t) = fixture.call("messages", bad_body).await;
                assert_eq!(s, StatusCode::BAD_REQUEST, "{t}");
            }
            assert_eq!(peer.calls.lock().unwrap().len(), count_before, "400 rejections must be zero-send");

            // Verify headers on upstream calls
            let calls = peer.calls.lock().unwrap();
            assert_eq!(calls.len(), 6);
            for (_, path, headers, _) in calls.iter() {
                assert_eq!(headers["authorization"], format!("Bearer {KEY}"));
                assert!(!headers.contains_key("cookie"));
                if path.ends_with("/messages") {
                    assert_eq!(headers["x-api-key"], KEY);
                    assert_eq!(headers["anthropic-version"], ANTHROPIC_VERSION);
                }
            }
        }).await;

        let rows = fixture.audits(10).await;
        assert_eq!(rows.iter().filter(|r| r.status == "completed").count(), 6);
        assert_eq!(fixture.remaining().await, 14);
        fixture.finish().await;
        peer.stop().await;
    })
    .await;
}

#[tokio::test]
async fn amd_radeon_detail_errors_and_usage_endpoint_work() {
    let peer = MockPeer::start(|path, _| {
        if path.contains("/usage") {
            let body = json!({
                "rpm_limit": 20, "daily_cost_limit_usd": 10,
                "daily_cost_used_usd": 2.5, "daily_cost_remaining_usd": 7.5,
                "daily_reset_timezone": "Asia/Shanghai", "daily_reset_at": "2026-11-29T00:00:00+08:00",
                "today": {"requests": 5, "total_tokens": 900}
            });
            return (200, "application/json", body.to_string().into_bytes());
        }
        (
            429,
            "application/json",
            json!({"detail":{"error":{"message":"Model API rate limit exceeded","type":"rate_limit_error","code":"token_rate_limit_exceeded"}}})
                .to_string()
                .into_bytes(),
        )
    })
    .await;

    test_support::origin(peer.origin.clone(), async {
        let quota = usage::fetch_usage(KEY).await.unwrap();
        assert_eq!(quota.unit, "pts");
        assert_eq!(quota.daily_remaining_pts, 7.5);
    })
    .await;

    let fixture = Box::pin(Fixture::new(&peer)).await;
    test_support::origin(peer.origin.clone(), async {
        let (s, t) = fixture
            .call(
                "chat/completions",
                json!({"model": PUBLIC_MODEL, "messages": [{"role": "user", "content": "hi"}]}),
            )
            .await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS, "{t}");
        assert!(t.contains("Model API rate limit exceeded"), "{t}");
    })
    .await;
    fixture.finish().await;
    peer.stop().await;
}
