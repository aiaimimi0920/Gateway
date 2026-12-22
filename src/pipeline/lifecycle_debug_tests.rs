//! Real Axum router, auth, routing and SQLite audit with an isolated loopback upstream.
use super::test_support::*;
use crate::debug_audit::Hub;
use axum::{body::Body, extract::ConnectInfo, http::Request, Router};
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::{net::SocketAddr, sync::Arc, time::Instant};
use tower::ServiceExt;

struct Lab {
    fixture: Fixture,
    hub: Arc<Hub>,
    router: Router,
    server: tokio::task::JoinHandle<()>,
    sent: Arc<std::sync::Mutex<Vec<Bytes>>>,
}
impl Lab {
    async fn new() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
        let calls = sent.clone();
        let http = move |body: Bytes| {
            let calls = calls.clone();
            async move {
                let request: Value = serde_json::from_slice(&body).unwrap();
                calls.lock().unwrap().push(body);
                mock_reply(request)
            }
        };
        let upstream = Router::new()
            .route(
                "/v1/responses",
                axum::routing::get(ws::upstream).post(http.clone()),
            )
            .fallback(http);
        let server = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let fixture = Fixture::with_quota(
            json!({"providers":[
                {"id":"lab-socket","base_url":base,"api_key":"synthetic-provider-secret",
                 "request_client_profile":"codex_cli","supported_models":["gpt-fixture"]},
                {"id":"debug-mock","base_url":base,"api_key":"synthetic-provider-secret",
                 "supported_models":["synthetic-model"],"request_wait":{"mode":"disabled"}},
                {"id":"lab-gemini","adapter":"gemini_api_compatible","protocol_family":"gemini",
                 "base_url":format!("{base}/v1beta"),"supported_models":["gemini-2.5-flash"],
                 "credentials":[{"id":"gem-1","api_key":"synthetic-provider-secret"}]},
                {"id":"lab-claude","adapter":"anthropic_compatible","protocol_family":"anthropic",
                 "base_url":base,"supported_models":["claude-sonnet-4-6"],
                 "credentials":[{"id":"ant-1","api_key":"synthetic-provider-secret"}]}
            ]}),
            "token_prepaid",
            1000000,
        )
        .await;
        let hub = Hub::new(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()));
        let router =
            crate::http::router::build_with_audit(fixture.console.state.clone(), hub.clone());
        Self {
            fixture,
            hub,
            router,
            server,
            sent,
        }
    }
    async fn admin(&self, op: Value, token: &str, grant: &str) -> axum::response::Response {
        self.router
            .clone()
            .oneshot(
                Request::post("/v1/internal/gateway/console/debug-audit")
                    .extension(ConnectInfo("127.0.0.1:3456".parse::<SocketAddr>().unwrap()))
                    .header("content-type", "application/json")
                    .header("x-management-token", token)
                    .header("x-secret-grant", grant)
                    .body(Body::from(op.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }
    async fn enabled(&self, enabled: bool) {
        let mut s = self.hub.status().await.unwrap()["settings"].clone();
        s["enabled"] = json!(enabled);
        self.hub
            .configure(serde_json::from_value(s).unwrap())
            .await
            .unwrap();
    }
    async fn request(&self, body: &str) -> (u128, Bytes) {
        self.post("/v1/responses", body).await
    }
    async fn post(&self, path: &str, body: &str) -> (u128, Bytes) {
        let start = Instant::now();
        let response = self
            .router
            .clone()
            .oneshot(
                Request::post(path)
                    .header("authorization", "Bearer public-api-contract-secret")
                    .header("cookie", "login=synthetic-cookie")
                    .header("session-id", "lab")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_owned()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let mut stream = response.into_body();
        let mut bytes = Vec::new();
        let mut elapsed = None;
        while let Some(frame) = stream.frame().await {
            if let Ok(chunk) = frame.unwrap().into_data() {
                bytes.extend_from_slice(&chunk);
                if elapsed.is_none() && bytes.windows(4).any(|w| w == b"mock") {
                    elapsed = Some(start.elapsed().as_micros());
                }
            }
        }
        assert!(
            status.is_success(),
            "{status} {}",
            String::from_utf8_lossy(&bytes)
        );
        (elapsed.unwrap_or(0), bytes.into())
    }
    async fn drain(&self) -> Value {
        loop {
            let status = self.hub.status().await.unwrap();
            if status["pending"] == 0 {
                return status;
            }
            tokio::task::yield_now().await;
        }
    }
    async fn finish(self) {
        self.server.abort();
        drop(self.router);
        self.fixture.close().await;
    }
}

#[test]
fn debug_audit_router() {
    run(roundtrip);
}
async fn roundtrip() {
    let lab = Lab::new().await;
    let input = r#"{ "model":"synthetic-model", "instructions":"私密代码 foo()", "input":"hit", "stream":false }"#;
    lab.request(input).await;
    let audit = lab.fixture.audit("completed").await;
    assert_eq!(lab.drain().await["count"], 0);
    let grant = console::grant_console_secret_access(&lab.fixture.console.state).await;
    let admin = console::MANAGEMENT_TOKEN;
    let op = json!({"action":"detail","id":audit.id,"raw":true});
    assert!(lab
        .admin(op.clone(), "public-api-contract-secret", &grant)
        .await
        .status()
        .is_client_error());
    assert!(lab
        .admin(op.clone(), admin, "")
        .await
        .status()
        .is_client_error());
    let res = lab.admin(op, admin, &grant).await;
    assert_eq!(res.status(), 200);
    assert!(res.headers()["cache-control"]
        .to_str()
        .unwrap()
        .contains("no-store"));
    assert_eq!(console::parse_json(res).await["state"], "not_retained");
    lab.enabled(true).await;
    for (text, usage) in [
        (input.to_string(), "positive"),
        (input.replace("hit", "zero"), "zero"),
        (input.replace("false", "true"), "positive"),
    ] {
        let (_, client) = lab.request(&text).await;
        let status = lab.drain().await;
        let rows = lab
            .fixture
            .local
            .list_audits(&Default::default())
            .await
            .unwrap();
        assert_eq!(status["count"], rows.len() - 1, "{status}");
        let mut matched = false;
        for row in rows {
            let meta = lab.hub.detail(row.id, None, true).await.unwrap();
            if meta["state"] == "not_retained" {
                continue;
            }
            let body = |name: &str| {
                meta["attachments"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|v| v["stage"] == name)
                    .map(|v| v["text"].as_str().unwrap())
                    .collect::<String>()
            };
            if body("entry") != text {
                continue;
            }
            assert_eq!(meta["state"], "retained", "{}", meta["issues"]);
            assert_eq!(
                body("wire").as_bytes(),
                lab.sent.lock().unwrap().last().unwrap().as_ref()
            );
            assert_eq!(body("client").as_bytes(), client.as_ref());
            for secret in [
                "public-api-contract-secret",
                "synthetic-provider-secret",
                "synthetic-cookie",
            ] {
                assert!(!meta.to_string().contains(secret));
            }
            let upstream = meta["stages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["stage"] == "upstream")
                .unwrap();
            assert_eq!(upstream["usage"]["read"], usage);
            if usage == "zero" {
                println!("DEBUG_SAMPLE {}", meta["comparison"]);
                assert!(meta["previous"].is_string());
            }
            matched = true;
        }
        assert!(matched);
    }
    let before = loop {
        let rows = lab
            .fixture
            .local
            .list_audits(&Default::default())
            .await
            .unwrap();
        if rows.iter().all(|row| row.status == "completed") {
            break rows;
        }
        tokio::task::yield_now().await;
    };
    let summary = lab.drain().await;
    assert_eq!(
        lab.hub
            .clear(summary["generation"].as_u64().unwrap())
            .await
            .unwrap()["count"],
        0
    );
    let after = lab
        .fixture
        .local
        .list_audits(&Default::default())
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(before).unwrap(),
        serde_json::to_value(after).unwrap()
    );
    lab.finish().await;
}

fn mock_reply(request: Value) -> ([(&'static str, &'static str); 1], String) {
    let json_header = [("content-type", "application/json")];
    if request["contents"].is_array() {
        return (json_header, json!({
            "candidates":[{"content":{"role":"model","parts":[{"text":"mock"}]},"finishReason":"STOP"}],
            "usageMetadata":{"promptTokenCount":2048,"cachedContentTokenCount":111,"candidatesTokenCount":1,"totalTokenCount":2049}
        }).to_string());
    }
    if request["model"] == "claude-sonnet-4-6" {
        return (json_header, json!({
            "id":"msg_1","type":"message","role":"assistant","model":"claude-sonnet-4-6",
            "content":[{"type":"text","text":"mock"}],"stop_reason":"end_turn",
            "usage":{"input_tokens":1024,"cache_read_input_tokens":0,"cache_creation_input_tokens":1024,"output_tokens":1}
        }).to_string());
    }
    if request["messages"].is_array() {
        return (json_header, json!({
            "id":"chatcmpl_1","object":"chat.completion","created":1,"model":"synthetic-model",
            "choices":[{"index":0,"message":{"role":"assistant","content":"mock"},"finish_reason":"stop"}],
            "usage":{"prompt_tokens":2048,"completion_tokens":1,"total_tokens":2049}
        }).to_string());
    }
    let cached = if request["input"] == "zero" { 0 } else { 1024 };
    let response = json!({"id":"resp_synthetic","model":"synthetic-model","object":"response",
        "status":"completed","output":[],"usage":{"input_tokens":2048,
        "input_tokens_details":{"cached_tokens":cached},"output_tokens":1,"total_tokens":2049}});
    if request["stream"] == true {
        let delta = json!({"type":"response.output_text.delta","delta":"mock"});
        let done = json!({"type":"response.completed","response":response});
        (
            [("content-type", "text/event-stream")],
            format!("data: {delta}\n\ndata: {done}\n\n"),
        )
    } else {
        (json_header, response.to_string())
    }
}

#[test]
fn debug_audit_protocols() {
    run(protocols);
}
async fn protocols() {
    let lab = Lab::new().await;
    lab.enabled(true).await;
    for (path, body, read) in [
        (
            "/v1/chat/completions",
            json!({"model":"synthetic-model","messages":[{"role":"user","content":"hello"}]}),
            "missing",
        ),
        (
            "/v1/messages",
            json!({"model":"claude-sonnet-4-6","max_tokens":16,"messages":[{"role":"user","content":"hello"}]}),
            "zero",
        ),
        (
            "/v1beta/models/gemini-2.5-flash:generateContent",
            json!({"contents":[{"role":"user","parts":[{"text":"hello"}]}]}),
            "positive",
        ),
    ] {
        let (_, client) = lab.post(path, &body.to_string()).await;
        let status = lab.drain().await;
        let mut found = false;
        for row in lab
            .fixture
            .local
            .list_audits(&Default::default())
            .await
            .unwrap()
        {
            let meta = lab.hub.detail(row.id, None, true).await.unwrap();
            if meta["path"] != path {
                continue;
            }
            assert_eq!(meta["state"], "retained", "{path} {}", meta["issues"]);
            assert_eq!(meta["comparison"]["finalUpstreamRead"], read, "{path}");
            assert!(!meta.to_string().contains("synthetic-provider-secret"));
            let data = |stage: &str| {
                meta["attachments"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|a| a["stage"] == stage)
                    .map(|a| a["text"].as_str().unwrap())
                    .collect::<String>()
            };
            assert_eq!(data("entry"), body.to_string());
            assert_eq!(
                data("wire").as_bytes(),
                lab.sent.lock().unwrap().last().unwrap().as_ref()
            );
            assert_eq!(data("client").as_bytes(), client.as_ref());
            found = true;
        }
        assert!(found, "{path} {status}");
    }
    lab.finish().await;
}

#[cfg(windows)]
#[path = "lifecycle_debug_bench.rs"]
mod bench;
#[path = "lifecycle_debug_limits.rs"]
mod limits;
#[path = "lifecycle_debug_ws.rs"]
mod ws;
