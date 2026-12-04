//! Exact trusted account authorization and conservative side-effect replay limits.
use axum::http::StatusCode;
use neuro_gateway::pipeline::{stage_send, PipelineOutput};
use neuro_gateway::protocol::canonical::{CanonicalTool, EndpointKind, MessageRole};
use serde_json::json;
use tokio::time::timeout;

use super::fixture::{
    authorize_candidates, candidate, context, TestState, Upstream, DEADLINE, JSON_REPLY,
};

#[tokio::test]
async fn no_explicit_allowlist_never_promotes_a_failed_proxy_to_another_account() {
    for ids in [None, Some(Vec::new()), Some(vec!["  ".to_string()])] {
        let failed = Upstream::start(
            StatusCode::INTERNAL_SERVER_ERROR,
            false,
            r#"{"error":{"message":"proxy fixture failed"}}"#,
        )
        .await;
        let official = Upstream::start(StatusCode::OK, false, JSON_REPLY).await;
        let fixture = TestState::new();
        let first = candidate(&failed, "proxy");
        // The label/profile deliberately cannot serve as authorization.
        let mut second = candidate(&official, "official-paid-fixture");
        second.protocol_profile = "chatgpt_official".to_string();
        let mut ctx = context(true, vec![first, second]);
        authorize_candidates(&mut ctx);
        ctx.route_policy_config
            .as_mut()
            .unwrap()
            .allowed_provider_account_ids = ids;
        let error = timeout(DEADLINE, stage_send::run(&mut ctx, &fixture.state))
            .await
            .unwrap()
            .err()
            .unwrap();
        assert_eq!(
            error.code.as_deref(),
            Some("provider_fallback_not_authorized")
        );
        assert_eq!(failed.requests().len(), 1);
        assert!(official.requests().is_empty());
        assert_eq!(ctx.route_attempt_count(), 1);
        assert!(ctx
            .request_budget
            .last_upstream_error()
            .unwrap()
            .message
            .contains("proxy fixture failed"));
        failed.finish().await;
        official.finish().await;
        fixture.finish().await;
    }
}

#[tokio::test]
async fn policy_denied_candidate_has_zero_requests_even_when_first_in_queue() {
    let denied = Upstream::start(StatusCode::OK, false, JSON_REPLY).await;
    let allowed = Upstream::start(StatusCode::OK, false, JSON_REPLY).await;
    let fixture = TestState::new();
    let first = candidate(&denied, "denied-official");
    let second = candidate(&allowed, "allowed-proxy");
    let mut ctx = context(false, vec![first, second.clone()]);
    authorize_candidates(&mut ctx);
    ctx.route_policy_config
        .as_mut()
        .unwrap()
        .allowed_provider_account_ids = Some(vec![format!(" {} ", second.provider_account_id)]);
    assert!(matches!(
        timeout(DEADLINE, stage_send::run(&mut ctx, &fixture.state))
            .await
            .unwrap()
            .unwrap(),
        PipelineOutput::Json(_)
    ));
    assert!(denied.requests().is_empty());
    assert_eq!(allowed.requests().len(), 1);
    assert_eq!(ctx.route_attempt_count(), 1);
    denied.finish().await;
    allowed.finish().await;
    fixture.finish().await;
}

#[tokio::test]
async fn account_ids_are_case_sensitive_and_all_denied_returns_explicit_error() {
    let upstream = Upstream::start(StatusCode::OK, false, JSON_REPLY).await;
    let fixture = TestState::new();
    let selected = candidate(&upstream, "exact-id");
    let mut ctx = context(false, vec![selected.clone()]);
    authorize_candidates(&mut ctx);
    ctx.route_policy_config
        .as_mut()
        .unwrap()
        .allowed_provider_account_ids = Some(vec![selected.provider_account_id.to_uppercase()]);
    let error = timeout(DEADLINE, stage_send::run(&mut ctx, &fixture.state))
        .await
        .unwrap()
        .err()
        .unwrap();
    assert_eq!(error.code.as_deref(), Some("provider_not_authorized"));
    assert_eq!(error.http_status, Some(403));
    assert_eq!(ctx.route_attempt_count(), 0);
    assert!(upstream.requests().is_empty());
    upstream.finish().await;
    fixture.finish().await;
}

#[tokio::test]
async fn tool_or_media_request_never_retries_or_creates_on_a_second_account() {
    for kind in [
        "tools",
        "tool_choice",
        "tool_history",
        "media",
        "unknown_404",
    ] {
        let failed = Upstream::start(
            if kind == "unknown_404" {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::SERVICE_UNAVAILABLE
            },
            false,
            r#"{"error":{"message":"side-effect fixture unavailable"}}"#,
        )
        .await;
        let untouched = Upstream::start(StatusCode::OK, false, JSON_REPLY).await;
        let fixture = TestState::new();
        let mut ctx = context(
            false,
            vec![
                candidate(&failed, "side-effect-first"),
                candidate(&untouched, "side-effect-second"),
            ],
        );
        authorize_candidates(&mut ctx);
        match kind {
            "tools" | "unknown_404" => ctx.canonical_req.tools.push(CanonicalTool {
                tool_type: "function".to_string(),
                name: Some("fixture_tool".to_string()),
                description: None,
                input_schema: Some(json!({"type":"object"})),
                raw: Default::default(),
            }),
            "tool_choice" => ctx.canonical_req.tool_choice = Some(json!("auto")),
            "tool_history" => ctx.canonical_req.messages[0].role = MessageRole::Tool,
            "media" => {
                ctx.canonical_req.endpoint_kind = EndpointKind::ImagesGenerations;
                ctx.canonical_req.raw_body = json!({"prompt":"local media fixture"});
            }
            _ => unreachable!(),
        }
        if matches!(kind, "tools" | "unknown_404" | "tool_history") {
            ctx.candidates[1].model_fallback_hop = 1;
            ctx.request_budget =
                neuro_gateway::pipeline::request_budget::RequestBudget::for_request(
                    &ctx.canonical_req,
                );
        }
        let error = timeout(DEADLINE, stage_send::run(&mut ctx, &fixture.state))
            .await
            .unwrap()
            .err()
            .unwrap_or_else(|| {
                panic!(
                    "{kind}: unexpected success with {} primary / {} fallback sends",
                    failed.requests().len(),
                    untouched.requests().len()
                )
            });
        if kind == "unknown_404" {
            // An untyped 404 is terminal before checking the retry budget.
            assert_eq!(error.http_status, Some(404));
            assert_eq!(error.request_budget_stop_reason(), None);
        } else {
            assert_eq!(
                error.request_budget_stop_reason(),
                Some("attempt_limit"),
                "{kind}"
            );
        }
        assert_eq!(failed.requests().len(), 1, "{kind}");
        assert!(untouched.requests().is_empty(), "{kind}");
        assert_eq!(ctx.route_attempt_count(), 1, "{kind}");
        failed.finish().await;
        untouched.finish().await;
        fixture.finish().await;
    }
}

#[tokio::test]
async fn buffered_success_handoff_prevents_a_second_network_call() {
    let upstream = Upstream::start(StatusCode::OK, false, JSON_REPLY).await;
    let fixture = TestState::new();
    let mut ctx = context(false, vec![candidate(&upstream, "buffered-handoff")]);
    assert!(stage_send::run(&mut ctx, &fixture.state).await.is_ok());
    let error = stage_send::run(&mut ctx, &fixture.state)
        .await
        .err()
        .unwrap();
    assert_eq!(
        error.request_budget_stop_reason(),
        Some("response_handed_off")
    );
    assert_eq!(upstream.requests().len(), 1);
    upstream.finish().await;
    fixture.finish().await;
}

#[tokio::test]
async fn standalone_explicit_route_authority_preserves_cross_proxy_fallback() {
    use neuro_gateway::routing::config::RouteConfigYaml;
    let failed = Upstream::start(
        StatusCode::INTERNAL_SERVER_ERROR,
        true,
        r#"{"error":{"message":"explicit route fixture failed"}}"#,
    )
    .await;
    let success = Upstream::start(StatusCode::OK, true, super::fixture::SSE_REPLY).await;
    let fixture = TestState::new();
    let doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers":[
            {"id":"explicit-first","base_url":failed.base_url,"api_key":"send-test-token"},
            {"id":"explicit-second","base_url":success.base_url,"api_key":"send-test-token"}
        ],
        "model_routes":[{"pattern":"caller-alias","provider_ids":["explicit-first","explicit-second"]}]
    })).unwrap();
    fixture.state.route_config.replace_document(doc).unwrap();
    let resolution = fixture
        .state
        .route_config
        .snapshot()
        .resolve_candidates_with_authorization_for_account_group(Some("caller-alias"), None)
        .unwrap();
    let mut ctx = context(true, resolution.candidates);
    ctx.explicit_fallback_provider_ids = resolution.explicit_provider_ids.unwrap();
    let PipelineOutput::Sse(mut stream) =
        timeout(DEADLINE, stage_send::run(&mut ctx, &fixture.state))
            .await
            .unwrap()
            .unwrap()
    else {
        panic!("expected fallback SSE")
    };
    use futures::StreamExt;
    while let Some(chunk) = stream.next().await {
        chunk.unwrap();
    }
    assert_eq!(failed.requests().len(), 1);
    assert_eq!(success.requests().len(), 1);
    assert_eq!(ctx.route_attempt_count(), 2);
    drop(stream);
    failed.finish().await;
    success.finish().await;
    fixture.finish().await;
}

#[tokio::test]
async fn custom_fallback_model_advances_after_primary_exhaustion_and_returns_requested_model() {
    use neuro_gateway::routing::config::RouteConfigYaml;
    let failed = Upstream::start(
        StatusCode::NOT_FOUND,
        false,
        r#"{"error":{"message":"model gpt-6.1-sol not found","code":"model_not_found"}}"#,
    )
    .await;
    let fallback_reply = r#"{"id":"chatcmpl-fb","object":"chat.completion","created":1,"model":"gpt-5.4","choices":[{"index":0,"message":{"role":"assistant","content":"ok from fallback"},"finish_reason":"stop"}]}"#;
    let success = Upstream::start(StatusCode::OK, false, fallback_reply).await;
    let fixture = TestState::new();
    let doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers":[
            {"id":"sol-upstream","base_url":failed.base_url,"api_key":"send-test-token","supported_models":["gpt-6.1-sol"]},
            {"id":"p54-upstream","base_url":success.base_url,"api_key":"send-test-token","supported_models":["gpt-5.4"]}
        ],
        "model_routes":[
            {"pattern":"gpt-6.1-sol","provider_ids":["sol-upstream"],"priority":20,"fallback_model":"gpt-5.4"},
            {"pattern":"gpt-5.4","provider_ids":["p54-upstream"],"priority":20}
        ]
    }))
    .unwrap();
    fixture.state.route_config.replace_document(doc).unwrap();
    let resolution = fixture
        .state
        .route_config
        .snapshot()
        .resolve_candidates_with_authorization_for_account_group(Some("gpt-6.1-sol"), None)
        .unwrap();
    let mut ctx = context(false, resolution.candidates);
    // A grant for model hop 1 cannot be spent by another primary-model candidate.
    ctx.candidates.insert(1, ctx.candidates[0].clone());
    ctx.canonical_req.requested_model = Some("gpt-6.1-sol".to_string());
    // Include a tool so `!replay_safe` (`max_attempts = 1` initially) also verifies hop budget grant.
    ctx.canonical_req.tools = vec![CanonicalTool {
        tool_type: "function".to_string(),
        name: Some("read_file".to_string()),
        description: Some("Read file".to_string()),
        input_schema: Some(json!({"type":"object","properties":{}})),
        raw: Default::default(),
    }];
    ctx.request_budget =
        neuro_gateway::pipeline::request_budget::RequestBudget::for_request(&ctx.canonical_req);
    ctx.explicit_fallback_provider_ids = resolution.explicit_provider_ids.unwrap();
    ctx.model_fallback_provider_ids = resolution.model_fallback_provider_ids;

    let PipelineOutput::Json(body) = timeout(DEADLINE, stage_send::run(&mut ctx, &fixture.state))
        .await
        .unwrap()
        .unwrap()
    else {
        panic!("expected fallback JSON response")
    };
    assert_eq!(failed.requests().len(), 1);
    assert_eq!(success.requests().len(), 1);
    assert_eq!(success.requests()[0].body["model"], "gpt-5.4");
    assert_eq!(ctx.resolved_model.as_deref(), Some("gpt-5.4"));
    assert_eq!(body["model"], "gpt-6.1-sol");

    failed.finish().await;
    success.finish().await;
    fixture.finish().await;
}
