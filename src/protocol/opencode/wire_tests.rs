//! Full-router loopback wire contract tests for OpenCode Console (`opencode-api`)
//! and OpenCode Go (`opencode-go-api`).
use super::*;
use crate::{access_balance::AccessBalanceStore, http::router::build_router, state::AppState};
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Request, StatusCode},
    response::Response,
    Router,
};
use futures::StreamExt;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tower::ServiceExt;

#[path = "../../../tests/console_contract_support/mod.rs"]
pub(super) mod support;

#[path = "console_wire_tests.rs"]
mod console_wire_tests;

#[path = "cli_parity_tests.rs"]
mod cli_parity_tests;

#[path = "free_wire_tests.rs"]
mod free_wire_tests;

pub(super) const PUBLIC_CHAT_MODEL: &str = "kimi-k3";
pub(super) const PUBLIC_EMB_MODEL: &str = "text-embedding-3-small";
pub(super) const METERED_KEY: &str = "oc_sk_metered_0123456789abcdef";
pub(super) const GO_KEY: &str = "oc_sk_go_plan_0123456789abcdef";

type RecordedCall = (String, String, HeaderMap, Value);

#[derive(Clone)]
struct MockState {
    calls: Arc<Mutex<Vec<RecordedCall>>>,
    handler: Arc<dyn Fn(&str, &HeaderMap, &Value) -> (u16, &'static str, Vec<u8>) + Send + Sync>,
}

pub(super) struct MockPeer {
    pub(super) origin: String,
    pub(super) calls: Arc<Mutex<Vec<RecordedCall>>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl MockPeer {
    pub(super) async fn start(
        handler: impl Fn(&str, &HeaderMap, &Value) -> (u16, &'static str, Vec<u8>)
            + Send
            + Sync
            + 'static,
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

    pub(super) async fn stop(mut self) {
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
    let (status, content_type, reply) = (state.handler)(&path, &parts.headers, &raw);
    state
        .calls
        .lock()
        .unwrap()
        .push((parts.method.to_string(), path, parts.headers, raw));
    let mut builder = Response::builder()
        .status(status)
        .header("content-type", content_type);
    if status == 429 {
        builder = builder.header("retry-after-ms", "20");
    }
    builder.body(Body::from(reply)).unwrap()
}

pub(super) struct Fixture {
    pub(super) state: Arc<AppState>,
    token: String,
    key_id: String,
}

impl Fixture {
    pub(super) async fn new(peer: &MockPeer, include_go: bool) -> Self {
        let mut providers = vec![json!({
            "id": METERED_PRESET,
            "preset": METERED_PRESET,
            "base_url": METERED_BASE,
            "explicit_credentials_only": true,
            "request_wait": {"mode": "disabled"},
            "supported_models": [PUBLIC_CHAT_MODEL, PUBLIC_EMB_MODEL],
            "credentials": [{
                "id": "metered-acc",
                "api_key": METERED_KEY,
                "supported_models": [PUBLIC_CHAT_MODEL, PUBLIC_EMB_MODEL]
            }]
        })];
        let mut route_ids = vec![METERED_PRESET];
        if include_go {
            providers.push(json!({
                "id": GO_PRESET,
                "preset": GO_PRESET,
                "base_url": GO_BASE,
                "explicit_credentials_only": true,
                "request_wait": {"mode": "disabled"},
                "supported_models": [PUBLIC_CHAT_MODEL, PUBLIC_EMB_MODEL],
                "credentials": [{
                    "id": "go-acc",
                    "api_key": GO_KEY,
                    "supported_models": [PUBLIC_CHAT_MODEL, PUBLIC_EMB_MODEL]
                }]
            }));
            route_ids.push(GO_PRESET);
        }
        let doc = json!({
            "providers": providers,
            "model_routes": [
                {"pattern": PUBLIC_CHAT_MODEL, "provider_ids": route_ids.clone(), "priority": 10, "enabled": true},
                {"pattern": PUBLIC_EMB_MODEL, "provider_ids": route_ids, "priority": 10, "enabled": true}
            ]
        });
        Self::with_routes(peer, doc, &[PUBLIC_CHAT_MODEL, PUBLIC_EMB_MODEL]).await
    }

    pub(super) async fn with_routes(peer: &MockPeer, doc: Value, models: &[&str]) -> Self {
        let root = std::env::temp_dir().join(format!("opencode-wire-{}", uuid::Uuid::new_v4()));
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
            None,
            json!({
                "ownerType": "user", "ownerId": "fixture", "resolvedProjectId": "local",
                "resolvedTenantId": "local", "keyKind": "normal", "publicKeyPrefix": "sk-gw",
                "displayName": "OpenCode test", "metadata": {"models": models}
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
            None,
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

    pub(super) async fn call_with_session(
        &self,
        endpoint: &str,
        session: Option<&str>,
        body: Value,
    ) -> (StatusCode, String) {
        let pairs: Vec<(&str, &str)> = session
            .map(|ses| vec![("x-opencode-session", ses)])
            .unwrap_or_default();
        self.call_with_headers(endpoint, &pairs, body).await
    }

    /// Send as an arbitrary client: gateway auth plus the client's own headers.
    pub(super) async fn call_with_headers(
        &self,
        endpoint: &str,
        pairs: &[(&str, &str)],
        body: Value,
    ) -> (StatusCode, String) {
        let (status, bytes, stream_failed) =
            self.call_stream_with_headers(endpoint, pairs, body).await;
        let mut text = String::from_utf8(bytes).unwrap();
        if stream_failed {
            text.push_str("\n<stream-protocol-error>");
        }
        (status, text)
    }

    pub(super) async fn call_stream_with_headers(
        &self,
        endpoint: &str,
        pairs: &[(&str, &str)],
        body: Value,
    ) -> (StatusCode, Vec<u8>, bool) {
        let mut builder = Request::post(format!("/v1/{endpoint}"))
            .header("authorization", format!("Bearer {}", self.token))
            .header("cookie", "foreign=leak")
            .header("content-type", "application/json");
        for (name, value) in pairs {
            builder = builder.header(*name, *value);
        }
        let resp = build_router(self.state.clone())
            .oneshot(builder.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let mut stream = resp.into_body().into_data_stream();
        let mut bytes = Vec::new();
        let mut stream_failed = false;
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(chunk) => bytes.extend_from_slice(&chunk),
                Err(_) => {
                    stream_failed = true;
                    break;
                }
            }
        }
        (status, bytes, stream_failed)
    }

    pub(super) async fn remaining(&self) -> i64 {
        AccessBalanceStore::from_state(&self.state)
            .unwrap()
            .get(&self.key_id)
            .await
            .unwrap()
            .unwrap()
            .remaining_messages
            .unwrap()
    }

    pub(super) async fn finish(self) {
        crate::runtime::mark_runtime_draining(&self.state, "opencode_wire_finish");
        self.state.shutdown.request("opencode_wire_finish");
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

pub(super) async fn post_json(
    state: &Arc<AppState>,
    path: &str,
    token: &str,
    secret_grant: Option<&str>,
    body: Value,
) -> (StatusCode, String) {
    let mut builder = Request::post(path)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json");
    if let Some(grant) = secret_grant {
        builder = builder.header("x-secret-grant", grant);
    }
    let resp = build_router(state.clone())
        .oneshot(builder.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn opencode_chat_responses_messages_and_embeddings_wire_roundtrip() {
    let peer = MockPeer::start(|path, hdrs, body| {
        assert!(!hdrs.contains_key("cookie"));
        assert_eq!(hdrs["user-agent"], cli_identity::default_user_agent());
        assert_eq!(hdrs["x-opencode-client"], cli_identity::CLI_NAME);
        assert_eq!(hdrs["accept"], cli_identity::ACCEPT);
        if path.ends_with("/messages") {
            assert!(!hdrs.contains_key("authorization"));
        } else {
            assert_eq!(hdrs["authorization"], format!("Bearer {METERED_KEY}"));
        }
        match path {
            "/inference/openai/v1/chat/completions" => {
                assert_eq!(hdrs["x-opencode-session"], "ses_fixed_thread_1");
                if body["stream"] == true {
                    let sse = concat!(
                        "data: {\"id\":\"chatcmpl_oc_1\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"kimi-k3\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"hello-sse\"},\"finish_reason\":null}]}\n\n",
                        "data: {\"id\":\"chatcmpl_oc_1\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"kimi-k3\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":4,\"total_tokens\":14}}\n\n",
                        "data: [DONE]\n\n"
                    );
                    (200, "text/event-stream", sse.as_bytes().to_vec())
                } else {
                    (
                        200,
                        "application/json",
                        json!({
                            "id": "chatcmpl_oc_json",
                            "object": "chat.completion",
                            "created": 1,
                            "model": "kimi-k3",
                            "choices": [{"index": 0, "message": {"role": "assistant", "content": "hello-json", "reasoning_content": "step-1"}, "finish_reason": "stop"}],
                            "usage": {"prompt_tokens": 12, "completion_tokens": 5, "total_tokens": 17, "opencode": {"tokens": {"input": 12, "output": 5, "cache_read": 8}}}
                        })
                        .to_string()
                        .into_bytes(),
                    )
                }
            }
            "/inference/openai/v1/responses" => {
                assert!(hdrs["x-opencode-session"].to_str().unwrap().starts_with("ses_"));
                (
                    200,
                    "application/json",
                    json!({
                        "id": "resp_oc_1",
                        "object": "response",
                        "status": "completed",
                        "model": "kimi-k3",
                        "output": [{"type": "message", "id": "msg_1", "status": "completed", "role": "assistant", "content": [{"type": "output_text", "text": "hello-responses"}]}],
                        "usage": {"input_tokens": 9, "output_tokens": 3, "total_tokens": 12}
                    })
                    .to_string()
                    .into_bytes(),
                )
            }
            "/inference/anthropic/v1/messages" => {
                assert_eq!(hdrs["x-api-key"], METERED_KEY);
                assert_eq!(hdrs["anthropic-version"], ANTHROPIC_VERSION);
                assert!(hdrs.contains_key("x-opencode-session"));
                (
                    200,
                    "application/json",
                    json!({
                        "id": "msg_oc_1", "type": "message", "role": "assistant", "model": "kimi-k3",
                        "content": [{"type": "text", "text": "hello-messages"}],
                        "stop_reason": "end_turn", "usage": {"input_tokens": 11, "output_tokens": 6}
                    })
                    .to_string()
                    .into_bytes(),
                )
            }
            "/inference/openai/v1/embeddings" => {
                assert!(!hdrs.contains_key("x-opencode-session"));
                (
                    200,
                    "application/json",
                    json!({
                        "object": "list", "model": "text-embedding-3-small",
                        "data": [{"object": "embedding", "index": 0, "embedding": [0.125, -0.5]}],
                        "usage": {"prompt_tokens": 3, "total_tokens": 3}
                    })
                    .to_string()
                    .into_bytes(),
                )
            }
            other => panic!("unexpected OpenCode path: {other}"),
        }
    })
    .await;

    let origin = peer.origin.clone();
    test_support::origin(origin, async {
        let fx = Fixture::new(&peer, false).await;

        let (st, chat_json) = fx
            .call_with_session(
                "chat/completions",
                Some("ses_fixed_thread_1"),
                json!({"model": PUBLIC_CHAT_MODEL, "messages": [{"role": "user", "content": "hi"}]}),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "{chat_json}");
        let v: Value = serde_json::from_str(&chat_json).unwrap();
        assert_eq!(v["choices"][0]["message"]["content"], "hello-json");

        let (st, chat_sse) = fx
            .call_with_session(
                "chat/completions",
                Some("ses_fixed_thread_1"),
                json!({"model": PUBLIC_CHAT_MODEL, "stream": true, "messages": [{"role": "user", "content": "hi"}]}),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "{chat_sse}");
        assert!(chat_sse.contains("hello-sse"));

        let (st, resp_json) = fx
            .call_with_session("responses", None, json!({"model": PUBLIC_CHAT_MODEL, "input": "hi"}))
            .await;
        assert_eq!(st, StatusCode::OK, "{resp_json}");
        assert!(resp_json.contains("hello-responses"));

        let (st, msg_json) = fx
            .call_with_session(
                "messages",
                None,
                json!({"model": PUBLIC_CHAT_MODEL, "max_tokens": 128, "messages": [{"role": "user", "content": "hi"}]}),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "{msg_json}");
        assert!(msg_json.contains("hello-messages"));

        let (st, emb_json) = fx
            .call_with_session(
                "embeddings",
                Some("ses_should_not_forward"),
                json!({"model": PUBLIC_EMB_MODEL, "input": "embed me"}),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "{emb_json}");
        assert!(emb_json.contains("0.125"));

        assert_eq!(peer.calls.lock().unwrap().len(), 5);
        fx.finish().await;
    })
    .await;
    peer.stop().await;
}
