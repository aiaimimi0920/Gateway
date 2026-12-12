//! Public Chat router → loopback ASB → SQLite audit/balance, independent of wire usage opt-in.
use super::{delta, done, fixture::Server, note};
use crate::{access_balance::AccessBalanceStore, db, http::router::build_router, state::AppState};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tower::ServiceExt;
#[path = "usage_lifecycle.rs"]
mod lifecycle;
#[path = "../../../../tests/console_contract_support/mod.rs"]
mod support;

struct Fixture {
    state: Arc<AppState>,
    token: String,
    key_id: String,
}

impl Fixture {
    async fn new() -> Self {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".tmp")
            .join(format!("dots-usage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let document = json!({"providers":[{
            "id":"dots-usage","preset":"dots","base_url":crate::protocol::dots::BASE_URL,
            "explicit_credentials_only":true,"request_wait":{"mode":"disabled"},
            "supported_models":["fixture-model"],"credentials":[{
                "id":"exact","api_key":"fixture-token","supported_models":["fixture-model"],
                "headers":{"ChatGPT-Account-Id":"fixture-account"}}]
        }],"model_routes":[]});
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
            serde_yaml::to_string(&document).unwrap(),
        )
        .unwrap();
        let mut state = Box::pin(crate::runtime::build_app_state(config))
            .await
            .unwrap();
        Arc::get_mut(&mut state).unwrap().upstream_client.http =
            rquest::Client::builder().no_proxy().build().unwrap();
        let response = call(&state, "/v1/internal/gateway/access/keys", support::MANAGEMENT_TOKEN,
            json!({"ownerType":"user","ownerId":"fixture","resolvedProjectId":"local","resolvedTenantId":"local",
                "keyKind":"normal","publicKeyPrefix":"sk-gw","displayName":"Dots usage contract",
                "metadata":{"models":["fixture-model"]}})).await;
        assert_eq!(response.status(), StatusCode::OK);
        let key: Value = serde_json::from_str(&drain(response.into_body()).await).unwrap();
        let key_id = key["id"].as_str().unwrap().to_owned();
        let token = key["token"].as_str().unwrap().to_owned();
        let response = call(
            &state,
            &format!("/v1/internal/gateway/access/keys/{key_id}/balances/adjust"),
            support::MANAGEMENT_TOKEN,
            json!({"balanceMode":"token_prepaid","totalTokens":100000,"remainingTokens":100000}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        drain(response.into_body()).await;
        Self {
            state,
            token,
            key_id,
        }
    }

    async fn audit(&self, status: &str) -> db::GatewayRequestAuditView {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let rows = self
                    .state
                    .local_runtime
                    .as_ref()
                    .unwrap()
                    .list_audits(&db::RequestAuditFilters::default())
                    .await
                    .unwrap();
                if rows.len() == 1 && rows[0].status == status {
                    return rows.into_iter().next().unwrap();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap()
    }

    async fn assert_settled_tokens(&self, expected: i64) {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let balance = AccessBalanceStore::from_state(&self.state)
                    .unwrap()
                    .get(&self.key_id)
                    .await
                    .unwrap()
                    .unwrap();
                if balance.remaining_tokens == Some(expected) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("terminal accounting settled exact upstream usage");
    }

    async fn finish(self) {
        crate::runtime::mark_runtime_draining(&self.state, "dots_usage_finish");
        self.state.shutdown.request("dots_usage_finish");
        tokio::time::timeout(Duration::from_secs(5), async {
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

async fn call(
    state: &Arc<AppState>,
    path: &str,
    token: &str,
    body: Value,
) -> axum::response::Response {
    Box::pin(
        build_router(state.clone()).oneshot(
            Request::post(path)
                .header("authorization", format!("Bearer {token}"))
                .header("x-management-token", token)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        ),
    )
    .await
    .unwrap()
}

async fn drain(body: Body) -> String {
    String::from_utf8(
        tokio::time::timeout(Duration::from_secs(10), body.collect())
            .await
            .unwrap()
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap()
}

fn usage() -> Value {
    note(
        "threadTokenUsageUpdated",
        json!({
            "threadId":"thread-fixture","turnId":"turn-fixture",
            "tokenUsage":{"last":{"inputTokens":7,"outputTokens":3,"totalTokens":10}}
        }),
    )
}

#[test]
fn dots_public_chat_hidden_usage_keeps_exact_audit_and_token_balance() {
    // Public router futures exceed the default Windows libtest stack in debug builds.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(60), public_usage_cases())
                        .await
                        .unwrap();
                });
        })
        .unwrap()
        .join()
        .unwrap();
}

async fn public_usage_cases() {
    Box::pin(async {
        for include in [None, Some(false), Some(true)] {
            for known in [false, true] {
                let mut events = vec![delta("fixture answer")];
                if known {
                    events.push(usage());
                }
                events.push(done());
                let server = Server::start(vec![events], false).await;
                let fixture = Box::pin(Fixture::new()).await;
                let mut body = json!({"model":"fixture-model","stream":true,
                    "messages":[{"role":"user","content":"hello"}]});
                if let Some(include) = include {
                    body["stream_options"] = json!({"include_usage":include});
                }
                super::super::STREAM_TEST_ENDPOINT
                    .scope(server.url.clone(), async {
                        let response =
                            call(&fixture.state, "/v1/chat/completions", &fixture.token, body)
                                .await;
                        let status = response.status();
                        let text = drain(response.into_body()).await;
                        assert_eq!(status, StatusCode::OK, "{text}");
                        assert!(text.contains("fixture answer") && text.contains("[DONE]"));
                        let frames: Vec<Value> = text
                            .lines()
                            .filter_map(|line| line.strip_prefix("data: "))
                            .filter(|data| *data != "[DONE]")
                            .map(|data| serde_json::from_str(data).unwrap())
                            .collect();
                        if include == Some(true) {
                            assert_eq!(
                                frames.iter().filter(|v| v["choices"] == json!([])).count(),
                                1
                            );
                            let public_usage =
                                &frames.iter().find(|v| v["choices"] == json!([])).unwrap()
                                    ["usage"];
                            if known {
                                assert_eq!(
                                    (
                                        public_usage["prompt_tokens"].as_u64(),
                                        public_usage["completion_tokens"].as_u64(),
                                        public_usage["total_tokens"].as_u64()
                                    ),
                                    (Some(7), Some(3), Some(10))
                                );
                            } else {
                                assert!(public_usage.is_null());
                            }
                        } else {
                            assert!(frames.iter().all(|v| v.get("usage").is_none()));
                        }
                        let row = fixture.audit("completed").await;
                        let expected = if known {
                            (Some(7), Some(3), Some(10))
                        } else {
                            (None, None, None)
                        };
                        assert_eq!(
                            (row.prompt_tokens, row.completion_tokens, row.total_tokens),
                            expected
                        );
                        assert_eq!(row.provider_account_id.as_deref(), Some("dots-usage"));
                        assert_eq!(
                            row.route_trace.as_ref().unwrap()["realCredentialRef"],
                            "exact"
                        );
                        assert_eq!(row.route_trace.as_ref().unwrap()["routeAttemptCount"], 1);
                        if known {
                            fixture.assert_settled_tokens(99990).await;
                        }
                    })
                    .await;
                fixture.finish().await;
            }
        }
    })
    .await;
}

#[tokio::test]
async fn dots_native_usage_is_not_published_before_final_frame_or_on_drop() {
    use futures::StreamExt;
    for consume_final in [false, true] {
        let server = Server::start(vec![vec![delta("answer"), usage(), done()]], false).await;
        let runtime = super::super::Runtime::default();
        let request = crate::protocol::openai::normalize_chat_completions(json!({
            "model":"fixture-model","stream":true,"messages":[{"role":"user","content":"hello"}]
        }))
        .unwrap();
        let response = super::with_caller(runtime.execute_stream_at(
            &rquest::Client::builder().no_proxy().build().unwrap(),
            Duration::from_secs(5),
            "account",
            &super::payload(),
            &request,
            "fixture-model",
            &server.url,
        ))
        .await
        .unwrap();
        let (response, handle) = response.split_native_usage();
        let handle = handle.unwrap();
        let crate::upstream::response_types::UpstreamStreamingResponse::NativeEvents(mut stream) =
            response
        else {
            panic!("native stream");
        };
        while let Some(frame) = stream.next().await {
            let frame = String::from_utf8(frame.unwrap().to_vec()).unwrap();
            if frame.contains("[DONE]") {
                break;
            }
            assert!(handle.lock().unwrap().is_none());
            if !consume_final && frame.contains("\"finish_reason\":\"stop\"") {
                break;
            }
        }
        drop(stream);
        let usage = handle.lock().unwrap().clone();
        assert_eq!(
            usage.map(|u| (u.prompt_tokens, u.completion_tokens, u.total_tokens)),
            consume_final.then_some((7, 3, 10))
        );
    }
}
