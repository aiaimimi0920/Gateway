//! Public-body completion/drop and late classified failures share the real audit finalizer.
use super::*;
use futures::StreamExt;

fn run<F: std::future::Future<Output = ()>>(case: impl FnOnce() -> F + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(60), case())
                        .await
                        .unwrap();
                });
        })
        .unwrap()
        .join()
        .unwrap();
}

async fn terminal_audit(fixture: &Fixture) -> db::GatewayRequestAuditView {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let rows = fixture
                .state
                .local_runtime
                .as_ref()
                .unwrap()
                .list_audits(&db::RequestAuditFilters::default())
                .await
                .unwrap();
            if rows.len() == 1
                && matches!(
                    rows[0].status.as_str(),
                    "completed" | "failed" | "cancelled"
                )
            {
                return rows.into_iter().next().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap()
}

#[test]
fn dots_public_chat_drop_after_done_settles_but_earlier_drop_refunds() {
    run(|| async {
        for include in [None, Some(false), Some(true)] {
            for boundary in ["text", "finish", "done"] {
                let server =
                    Server::start(vec![vec![delta("answer"), usage(), done()]], false).await;
                let fixture = Box::pin(Fixture::new()).await;
                let mut body = json!({"model":"fixture-model","stream":true,
                    "messages":[{"role":"user","content":"hello"}]});
                if let Some(include) = include {
                    body["stream_options"] = json!({"include_usage":include});
                }
                super::super::super::STREAM_TEST_ENDPOINT
                    .scope(server.url.clone(), async {
                        let response =
                            call(&fixture.state, "/v1/chat/completions", &fixture.token, body)
                                .await;
                        assert_eq!(response.status(), StatusCode::OK);
                        let mut stream = response.into_body().into_data_stream();
                        loop {
                            let frame = stream.next().await.unwrap().unwrap();
                            let text = std::str::from_utf8(&frame).unwrap();
                            let reached = match boundary {
                                "text" => text.contains("\"content\":\"answer\""),
                                "finish" => text.contains("\"finish_reason\":\"stop\""),
                                _ => text.lines().any(|line| line == "data: [DONE]"),
                            };
                            if reached {
                                break;
                            }
                        }
                        // Deliberately do not poll EOF: the public terminal frame is the receipt.
                        drop(stream);
                        let row = terminal_audit(&fixture).await;
                        let completed = boundary == "done";
                        assert_eq!(
                            row.status,
                            if completed { "completed" } else { "cancelled" },
                            "include={include:?}, boundary={boundary}"
                        );
                        assert_eq!(row.total_tokens, completed.then_some(10));
                        if completed {
                            assert_eq!(
                                (row.prompt_tokens, row.completion_tokens),
                                (Some(7), Some(3))
                            );
                        } else {
                            let trace = row.route_trace.as_ref().unwrap();
                            assert!(trace["failureClass"].is_null());
                            assert!(trace["upstreamErrorStatus"].is_null());
                        }
                        fixture
                            .assert_settled_tokens(if completed { 99990 } else { 100000 })
                            .await;
                    })
                    .await;
                fixture.finish().await;
            }
        }
    });
}

#[test]
fn dots_public_late_rpc_error_keeps_classification_and_never_charges_partial_usage() {
    run(|| async {
        for (responses, code) in [
            (false, "RESOURCE_EXHAUSTED"),
            (true, "RESOURCE_EXHAUSTED"),
            (false, "fixture_sensitive_token_0123456789"),
            (true, "fixture_sensitive_token_0123456789"),
        ] {
            let server = Server::start(
                vec![vec![
                    delta("partial"),
                    usage(),
                    note(
                        "error",
                        json!({
                            "threadId":"thread-fixture","turnId":"turn-fixture","willRetry":false,
                            "error":{"httpStatus":429,"code":code,"message":"fixture backoff"}
                        }),
                    ),
                ]],
                false,
            )
            .await;
            let fixture = Box::pin(Fixture::new()).await;
            let (path, body) = if responses {
                (
                    "/v1/responses",
                    json!({"model":"fixture-model","stream":true,"input":"hello"}),
                )
            } else {
                (
                    "/v1/chat/completions",
                    json!({"model":"fixture-model","stream":true,
                    "messages":[{"role":"user","content":"hello"}]}),
                )
            };
            super::super::super::STREAM_TEST_ENDPOINT
                .scope(server.url.clone(), async {
                    let response = call(&fixture.state, path, &fixture.token, body).await;
                    assert_eq!(response.status(), StatusCode::OK);
                    let mut stream = response.into_body().into_data_stream();
                    let mut partial = false;
                    loop {
                        match stream.next().await.expect("late failure, not clean EOF") {
                            Ok(frame) => {
                                let text = std::str::from_utf8(&frame).unwrap();
                                partial |= text.contains("partial");
                                assert!(
                                    !text.contains("response.completed")
                                        && !text.contains("[DONE]")
                                );
                            }
                            Err(_) => break,
                        }
                    }
                    drop(stream);
                    assert!(partial);
                    let row = terminal_audit(&fixture).await;
                    assert_eq!(row.status, "failed");
                    assert!(row.total_tokens.is_none());
                    let trace = row.route_trace.as_ref().unwrap();
                    assert_eq!(trace["terminationReason"], "upstream_interrupted");
                    assert_eq!(trace["upstreamErrorStatus"], 429);
                    assert!(trace["errorCode"].is_null());
                    assert!(!trace.to_string().contains(code));
                    assert_eq!(trace["failureClass"], "rate_limited");
                    assert_eq!(trace["fallbackEligible"], false);
                    assert_eq!(trace["routeAttemptCount"], 1);
                    assert_eq!(trace["realCredentialRef"], "exact");
                    fixture.assert_settled_tokens(100000).await;
                })
                .await;
            server.wait_for("InterruptTurn").await;
            fixture.finish().await;
        }
    });
}
