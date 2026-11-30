//! Loopback wire contract tests for OpenCode Go billing isolation, catalog endpoints,
//! and Go subscription usage meter lookup.
use super::*;
use crate::protocol::opencode::test_support;
use axum::http::StatusCode;
use serde_json::{json, Value};

#[tokio::test]
async fn opencode_go_quota_429_never_spills_over_to_metered_and_console_endpoints_work() {
    let peer = MockPeer::start(|path, hdrs, _| match path {
        "/inference/go/openai/v1/chat/completions" => {
            assert_eq!(hdrs["authorization"], format!("Bearer {GO_KEY}"));
            (
                429,
                "application/json",
                json!({"error": {"message": "Go 5-hour rolling window exhausted"}})
                    .to_string()
                    .into_bytes(),
            )
        }
        "/inference/v1/models" => (
            200,
            "application/json",
            json!({
                "object": "list",
                "data": [
                    {"id": "gpt-6.1-sol", "type": "chat", "cost": {"text": {"input": {"price": 2.0}, "output": {"price": 8.0}}}},
                    {"id": "big-pickle", "type": "chat", "cost": {"text": {"input": {"price": 0.0}, "output": {"price": 0.0}}}},
                    {"id": "gpt-image-2.5-sunburst", "type": "image"}
                ]
            })
            .to_string()
            .into_bytes(),
        ),
        "/inference/go/v1/models" => (
            200,
            "application/json",
            json!({
                "object": "list",
                "data": [
                    {"id": "kimi-k3", "type": "chat"},
                    {"id": "beam-free", "type": "chat"}
                ]
            })
            .to_string()
            .into_bytes(),
        ),
        "/inference/go/v1/usage" => {
            assert_eq!(hdrs["authorization"], format!("Bearer {GO_KEY}"));
            (
                200,
                "application/json",
                json!({
                    "usage": {
                        "rolling": {"status": "ok", "percent": 25, "resetsAt": "2026-11-29T16:00:00.000Z"},
                        "weekly": {"status": "ok", "percent": 50, "resetsAt": "2026-11-30T00:00:00.000Z"},
                        "monthly": {"status": "ok", "percent": 60, "resetsAt": "2026-12-01T00:00:00.000Z"}
                    }
                })
                .to_string()
                .into_bytes(),
            )
        }
        other => panic!("unexpected path (must not hit metered!): {other}"),
    })
    .await;

    let origin = peer.origin.clone();
    test_support::origin(origin, async {
        let fx = Fixture::new(&peer, true).await;
        let (st, _) = fx
            .call_with_session(
                "chat/completions",
                Some("ses_go_1"),
                json!({"model": PUBLIC_CHAT_MODEL, "messages": [{"role": "user", "content": "hi"}]}),
            )
            .await;
        assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(fx.remaining().await, 20);
        // Every outbound attempt stays pinned to Go, zero fallback to metered Console!
        {
            let calls = peer.calls.lock().unwrap();
            assert!(!calls.is_empty());
            assert!(calls
                .iter()
                .all(|c| c.1 == "/inference/go/openai/v1/chat/completions"));
        }

        // Verify secret-grant protected Console catalog & Go usage endpoints.
        let (st, grant_raw) = post_json(
            &fx.state,
            "/v1/internal/gateway/console/session/confirm-secret-access",
            support::MANAGEMENT_TOKEN,
            None,
            json!({"token": support::MANAGEMENT_TOKEN}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{grant_raw}");
        let grant = serde_json::from_str::<Value>(&grant_raw).unwrap()["grant"]
            .as_str()
            .unwrap()
            .to_owned();

        let (st, cat_metered) = post_json(
            &fx.state,
            "/v1/internal/gateway/console/opencode-model-catalog",
            support::MANAGEMENT_TOKEN,
            Some(&grant),
            json!({"credentialId": "metered-acc"}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{cat_metered}");
        let cm: Value = serde_json::from_str(&cat_metered).unwrap();
        assert_eq!(cm["catalog"]["models"], json!(["gpt-6.1-sol"]));

        let (st, cat_go) = post_json(
            &fx.state,
            "/v1/internal/gateway/console/opencode-go-model-catalog",
            support::MANAGEMENT_TOKEN,
            Some(&grant),
            json!({"credentialId": "go-acc"}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{cat_go}");
        let cg: Value = serde_json::from_str(&cat_go).unwrap();
        assert_eq!(cg["catalog"]["models"], json!(["kimi-k3", "beam-free"]));

        let (st, go_usage) = post_json(
            &fx.state,
            "/v1/internal/gateway/console/opencode-go-usage",
            support::MANAGEMENT_TOKEN,
            Some(&grant),
            json!({"credentialId": "go-acc"}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{go_usage}");
        let gu: Value = serde_json::from_str(&go_usage).unwrap();
        assert_eq!(gu["usage"]["rolling"]["percent"], 25);

        fx.finish().await;
    })
    .await;
    peer.stop().await;
}
