//! Exercise public routes with local accounting, not just the upstream request builder.
use super::*;
use crate::{db, http::router::build_router, local_runtime::LocalRuntime};
use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use std::{sync::Arc, time::Duration};
use tower::ServiceExt;
#[path = "../../../tests/console_contract_support/mod.rs"]
mod support;

#[test]
fn workbuddy_public_chat_responses_messages_and_audit() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(60), run())
                        .await
                        .unwrap()
                });
        })
        .unwrap()
        .join()
        .unwrap();
}

async fn run() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new().route("/v2/chat/completions", post(peer)),
        )
        .await
        .unwrap()
    });
    let doc = json!({"providers":[{"id":"workbuddy-cn","preset":"workbuddy-cn","base_url":Region::Cn.base(),
        "explicit_credentials_only":true,"supported_models":["fixture"],
        "credentials":[{"id":"exact","api_key":account(Region::Cn).api_key,"supported_models":["fixture"]}]}],
        "model_routes":[{"pattern":"fixture","provider_ids":["workbuddy-cn"]}]});
    let mut fixture =
        support::ConsoleStateFixture::new(serde_json::from_value(doc).unwrap(), false);
    let local = LocalRuntime::open(&fixture.routes_file().parent().unwrap().join("local"))
        .await
        .unwrap();
    let state = Arc::get_mut(&mut fixture.state).unwrap();
    state.local_runtime = Some(local.clone());
    state.upstream_client = UpstreamClient::new(5);
    let http = rquest::Client::builder().no_proxy().build().unwrap();
    assert!(state.upstream_client.wait_http.set(http.clone()).is_ok());
    state.upstream_client.http = http;
    let mut count = 0;
    for (endpoint, terminal) in [
        ("chat/completions", "[DONE]"),
        ("responses", "response.completed"),
        ("messages", "message_stop"),
    ] {
        for stream in [false, true] {
            let body = if endpoint == "responses" {
                json!({"model":"fixture","input":"question","max_output_tokens":64,"stream":stream,"store":false})
            } else {
                json!({"model":"fixture","messages":[{"role":"user","content":"question"}],"max_tokens":64,"stream":stream})
            };
            let req = Request::post(format!("/v1/{endpoint}"))
                .header("authorization", "Bearer public-api-contract-secret")
                .header("cookie", "caller-secret")
                .header("x-user-id", "foreign")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();
            let res = PORT
                .scope(port, build_router(fixture.state.clone()).oneshot(req))
                .await
                .unwrap();
            let status = res.status();
            let data =
                String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec())
                    .unwrap();
            assert_eq!(status, StatusCode::OK, "{endpoint}/{stream}: {data}");
            assert!(data.contains("合成答案"), "{endpoint}/{stream}: {data}");
            assert!(!stream || data.contains(terminal), "{endpoint}: {data}");
            count += 1;
            let rows = tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let rows = local
                        .list_audits(&db::RequestAuditFilters::default())
                        .await
                        .unwrap();
                    if rows.len() == count
                        && rows
                            .iter()
                            .all(|r| !matches!(r.status.as_str(), "started" | "running"))
                    {
                        break rows;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            for row in rows {
                assert_eq!(row.status, "completed");
                assert_eq!(row.provider_account_id.as_deref(), Some("workbuddy-cn"));
                assert_eq!(
                    row.route_trace.as_ref().unwrap()["realCredentialRef"],
                    "exact"
                );
                assert_eq!(
                    (row.prompt_tokens, row.completion_tokens, row.total_tokens),
                    (Some(2), Some(3), Some(5))
                );
                assert!(!serde_json::to_string(&row)
                    .unwrap()
                    .contains("fixture-token"));
            }
        }
    }
    local.close().await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
