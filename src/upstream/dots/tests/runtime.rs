use super::{fixture::Server, *};

fn http() -> rquest::Client {
    let mut ambient = rquest::header::HeaderMap::new();
    ambient.insert(
        "cookie",
        rquest::header::HeaderValue::from_static("ambient-cookie"),
    );
    ambient.insert(
        "x-api-key",
        rquest::header::HeaderValue::from_static("ambient-key"),
    );
    rquest::Client::builder()
        .default_headers(ambient)
        .no_proxy()
        .build()
        .unwrap()
}

async fn run(
    runtime: &Runtime,
    server: &Server,
    account: &str,
    payload: &ProviderAccountPayload,
    request: &CanonicalRelayRequest,
) -> Result<CanonicalRelayResponse, GatewayError> {
    with_caller(runtime.execute_at(
        &http(),
        Duration::from_secs(3),
        account,
        payload,
        request,
        "fixture-model",
        &server.url,
    ))
    .await
}

#[tokio::test]
async fn dots_real_http_order_headers_chunking_and_unknown_usage() {
    let server = Server::start(vec![vec![delta("hello 世界"), done()]], false).await;
    let response = run(
        &Runtime::default(),
        &server,
        "account-a",
        &payload(),
        &request(false),
    )
    .await
    .unwrap();
    assert_eq!(response.text, "hello 世界");
    assert!(response.usage.is_none());
    assert_eq!(response.model_declaration.unwrap().value, "fixture-model");
    assert_eq!(server.methods(), ["Prewarm", "Attach", "AddUserMessage"]);
    for (headers, _) in server.seen() {
        assert_eq!(headers["authorization"], "Bearer fixture-token");
        assert_eq!(headers["chatgpt-account-id"], "fixture-account");
        assert!(headers.get("cookie").is_none());
        assert!(headers.get("x-api-key").is_none());
    }
    assert_eq!(server.seen()[1].0["accept"], "application/x-ndjson");
    assert_eq!(
        server.seen()[2].1["request"]["input"]["values"],
        json!([{"text":{"text":"hello"}}])
    );
}

#[tokio::test]
async fn dots_tool_roundtrip_reattaches_before_results_and_never_resends_user_message() {
    let server = Server::start(
        vec![
            vec![
                tool_lifecycle("itemStarted", "gateway_tool_0"),
                tool("server-call-1"),
            ],
            vec![
                tool_lifecycle("itemCompleted", "gateway_tool_0"),
                tool_lifecycle("itemStarted", "gateway_tool_0"),
                tool("server-call-2"),
            ],
            vec![
                tool_lifecycle("itemCompleted", "gateway_tool_0"),
                delta("finished"),
                done(),
            ],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let first = run(&runtime, &server, "account-a", &payload(), &request(true))
        .await
        .unwrap();
    assert_eq!(first.finish_reason.as_deref(), Some("tool_calls"));
    assert_eq!(first.tool_calls[0].name.as_deref(), Some("read_file"));
    let second = run(
        &runtime,
        &server,
        "account-a",
        &payload(),
        &continued(&first.tool_calls),
    )
    .await
    .unwrap();
    let third = run(
        &runtime,
        &server,
        "account-a",
        &payload(),
        &continued(&second.tool_calls),
    )
    .await
    .unwrap();
    assert_eq!(third.text, "finished");
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Attach",
            "RespondServerRequest",
            "Attach",
            "RespondServerRequest"
        ]
    );
    let seen = server.seen();
    assert_eq!(seen[4].1["request"]["requestId"], "server-call-1");
    assert_eq!(
        seen[4].1["request"]["result"]["dynamicToolCallResponse"]["contentItems"]["values"],
        json!([{"inputText":{"text":"fixture output"}}])
    );
    assert_eq!(seen[6].1["request"]["requestId"], "server-call-2");
    assert!(run(
        &runtime,
        &server,
        "account-a",
        &payload(),
        &continued(&first.tool_calls)
    )
    .await
    .is_err());
    assert_eq!(server.seen().len(), 7);
}

#[tokio::test]
async fn dots_tool_results_require_whole_batch_identity_and_configuration_before_send() {
    let server = Server::start(
        vec![vec![tool("call-1"), tool("call-2")], vec![], vec![done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let first = run(&runtime, &server, "account-a", &payload(), &request(true))
        .await
        .unwrap();
    let all = continued(&first.tool_calls);
    assert!(run(&runtime, &server, "account-b", &payload(), &all)
        .await
        .is_err());
    let mut different_token = payload();
    different_token.api_key = "different-fixture-token".into();
    assert!(run(&runtime, &server, "account-a", &different_token, &all)
        .await
        .is_err());
    assert!(run(
        &runtime,
        &server,
        "account-a",
        &payload(),
        &continued(&first.tool_calls[..1])
    )
    .await
    .is_err());
    let mut different_schema = all.clone();
    different_schema.tools[0].description = Some("changed".into());
    assert!(run(
        &runtime,
        &server,
        "account-a",
        &payload(),
        &different_schema
    )
    .await
    .is_err());
    assert_eq!(server.seen().len(), 3);
    assert!(run(&runtime, &server, "account-a", &payload(), &all)
        .await
        .is_ok());
    assert_eq!(server.seen().len(), 6);
}

#[tokio::test]
async fn dots_eof_failed_turn_and_mismatch_are_not_success_or_retryable() {
    for events in [
        vec![delta("incomplete")],
        vec![note(
            "turnCompleted",
            json!({"turn":{"id":"turn-fixture","status":"TURN_STATUS_FAILED"}}),
        )],
        vec![
            note(
                "configurationUpdate",
                json!({"turnId":"turn-fixture","model":"different-model"}),
            ),
            done(),
        ],
        vec![
            note(
                "itemAgentMessageDelta",
                json!({"turnId":"other-turn","itemId":"m","delta":"bad"}),
            ),
            done(),
        ],
    ] {
        let server = Server::start(vec![events], true).await;
        let error = run(
            &Runtime::default(),
            &server,
            "account-a",
            &payload(),
            &request(false),
        )
        .await
        .unwrap_err();
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
    }
}

#[tokio::test]
async fn dots_redirect_and_throttle_preserve_failure_without_resubmission() {
    for status in [302, 401, 403, 429] {
        let server = Server::with_status(vec![], false, status).await;
        let error = run(
            &Runtime::default(),
            &server,
            "account-a",
            &payload(),
            &request(false),
        )
        .await
        .unwrap_err();
        assert!(!error.retryable);
        assert_eq!(server.seen().len(), 1);
        if status == 429 {
            assert_eq!(error.http_status, Some(429));
        }
    }
}

#[tokio::test]
async fn dots_live_catalog_uses_discovery_without_generation() {
    let server = Server::start(vec![], false).await;
    let rpc =
        super::super::transport::Rpc::new(&http(), Duration::from_secs(3), &payload(), &server.url)
            .unwrap();
    assert_eq!(super::super::models(&rpc).await.unwrap(), ["fixture-model"]);
    assert_eq!(server.methods(), ["ListModels"]);
    assert_eq!(server.seen()[0].1["request"]["limit"], 100);
}
