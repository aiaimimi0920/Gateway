//! Dots continuation narrows authorized candidates, never widens account eligibility.
use super::*;
use crate::upstream::dots::ContinuationPin;
use serde_json::json;

fn store() -> RouteConfigStore {
    let credentials: Vec<_> = (0..8)
        .map(|i| {
            json!({
                "id":format!("dots-{i}"),"api_key":"synthetic","supported_models":["actual-model"]
            })
        })
        .collect();
    RouteConfigStore::from_document(
        serde_json::from_value(json!({
        "providers":[{"id":"dots-account","preset":"dots","base_url":crate::protocol::dots::BASE_URL,
            "explicit_credentials_only":true,"supported_models":["actual-model"],
                "credentials":credentials}],
            "aliases":{"public-model":"actual-model"}
        }))
        .unwrap(),
    )
    .unwrap()
}

fn context() -> PipelineContext {
    PipelineContext::new(
        crate::protocol::responses::normalize_responses(json!({
            "model":"public-model","input":"continue"
        }))
        .unwrap(),
        Some("synthetic-caller".into()),
    )
}

fn pin() -> ContinuationPin {
    ContinuationPin {
        provider_account_id: "dots-account".into(),
        credential_id: Some("dots-7".into()),
        model: "actual-model".into(),
    }
}

fn candidate() -> RouteCandidate {
    let mut candidate = store().resolve_candidates(Some("public-model")).remove(0);
    candidate.payload.credential_id = Some("dots-7".into());
    candidate.provider_credential_id = Some("dots-7".into());
    candidate.upstream_model = Some("actual-model".into());
    candidate
}

fn desktop_context() -> PipelineContext {
    let body = crate::protocol::responses::desktop_tools_fixture("public-model", true);
    PipelineContext::new(
        crate::protocol::responses::normalize_responses(body).unwrap(),
        Some("synthetic-caller".into()),
    )
}

#[cfg(feature = "family-openai-compatible-official-api")]
#[tokio::test]
async fn dots_desktop_request_skips_dots_and_does_not_select_an_unauthorized_native_route() {
    let mut doc = serde_json::to_value(store().snapshot().document()).unwrap();
    doc["providers"].as_array_mut().unwrap().push(json!({
        "id":"native", "adapter":"openai_compatible", "base_url":"https://loopback.invalid",
        "supported_models":["actual-model"],"api_key":"fixture","request_client_profile":"codex_cli"
    }));
    let state = make_state_with_route_store(
        RouteConfigStore::from_document(serde_json::from_value(doc).unwrap()).unwrap(),
    );

    let mut ctx = desktop_context();
    crate::protocol::dots::TEST_DESKTOP_TOOLS
        .scope(false, Box::pin(run(&mut ctx, &state)))
        .await
        .unwrap();
    assert_eq!(ctx.candidates.len(), 1);
    assert_eq!(ctx.candidates[0].provider_account_id, "native");
    assert!(ctx.rejected_candidates.iter().any(|rejected| {
        rejected.provider_account_id == "dots-account"
            && rejected.reason == "dots_unsupported_request"
    }));
    assert_eq!(ctx.route_attempt_count(), 0);

    let mut ctx = desktop_context();
    ctx.route_policy_config = Some(
        serde_json::from_value(json!({"allowedProviderAccountIds":["dots-account"]})).unwrap(),
    );
    let error = crate::protocol::dots::TEST_DESKTOP_TOOLS
        .scope(false, Box::pin(run(&mut ctx, &state)))
        .await
        .unwrap_err();
    assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
    assert!(error.message.contains("additional_tools"));
    assert!(ctx.candidates.is_empty());
    assert_eq!(ctx.route_attempt_count(), 0);
}

#[cfg(feature = "family-openai-compatible-official-api")]
#[test]
fn dots_desktop_tools_keep_the_native_billing_row_only() {
    let mut ctx = desktop_context();
    let dots = candidate();
    let mut native = dots.clone();
    native.provider_account_id = "native".into();
    native.adapter = "openai_compatible".into();
    native.payload = serde_json::from_value(json!({
        "adapter":"openai_compatible","base_url":"https://loopback.invalid","api_key":"fixture",
        "request_client_profile":"codex_cli"
    }))
    .unwrap();
    let mut bridge = native.clone();
    bridge.provider_account_id = "chat-only".into();
    bridge.adapter = "anthropic_compatible".into();
    bridge.payload.adapter = bridge.adapter.clone();
    let (candidates, rows) = crate::protocol::dots::TEST_DESKTOP_TOOLS
        .sync_scope(false, || {
            super::super::dots::retain_native_tools(
                &mut ctx,
                vec![dots, bridge, native],
                Some(vec!["dots-source", "bridge-source", "native-source"]),
                None,
            )
        })
        .unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].provider_account_id, "native");
    assert_eq!(rows.unwrap(), ["native-source"]);
}

#[cfg(feature = "family-openai-compatible-official-api")]
#[tokio::test]
async fn dots_disabled_keeps_codex_oauth_native_desktop_history_through_send() {
    use axum::{http::header, routing::post, Json, Router};
    use futures::StreamExt;
    use serde_json::Value;
    use std::{sync::Mutex, time::Duration};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let captured = Arc::new(Mutex::new(Vec::new()));
    let requests = captured.clone();
    let app = Router::new().route(
        "/backend-api/codex/responses",
        post(move |Json(body): Json<Value>| async move {
            requests.lock().unwrap().push(body);
            (
                [(header::CONTENT_TYPE, "text/event-stream")],
                concat!(
                    "event: response.completed\n",
                    "data: {\"type\":\"response.completed\",\"response\":",
                    "{\"id\":\"resp_fixture\",\"status\":\"completed\",",
                    "\"model\":\"gpt-6.2-sol\",\"output\":[]}}\n\n"
                ),
            )
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let store = RouteConfigStore::from_document(
        serde_json::from_value(json!({"providers":[
            {"id":"dots-account","preset":"dots","base_url":crate::protocol::dots::BASE_URL,
             "explicit_credentials_only":true,"supported_models":["gpt-6.2-sol"],
             "credentials":[{"id":"dots-disabled","api_key":"fixture","enabled":false}]},
            {"id":"chat-only","base_url":base,"adapter":"openai_compatible",
             "chat_completions_path":"/v1/chat/completions",
             "supported_models":["gpt-6.2-sol"],"api_key":"fixture"},
            {"id":"chatgpt","preset":"chatgpt-codex-oauth-official-api",
             "base_url":format!("{base}/backend-api/codex"),"request_client_profile":"codex_cli",
             "explicit_credentials_only":true,"supported_models":["gpt-6.2-sol"],
             "credentials":[{"id":"oauth-fixture","api_key":"fixture"}]}
        ]}))
        .unwrap(),
    )
    .unwrap();
    let state = make_state_with_route_store(store);
    state.redis_pool.close();
    let mut raw = crate::protocol::responses::desktop_tools_fixture("gpt-6.2-sol", true);
    raw["tools"] = raw["input"][0]["tools"].clone();
    raw["input"].as_array_mut().unwrap().extend([
        json!({"type":"message","role":"assistant","id":"item_foreign","content":[
            {"type":"output_text","text":"Local assistant turn"}]}),
        json!({"type":"function_call","namespace":"fixture","name":"fixture_function",
            "call_id":"call_fixture","arguments":{"city":"杭州"}}),
        json!({"type":"function_call_output","call_id":"call_fixture","output":"fixture output"}),
        json!({"role":"user","content":"Next turn"}),
        json!({"type":"function_call_output","id":"fco_00000000-0000-4000-8000-000000000001",
            "namespace":"agent","name":"goal_objective","output":"Fixture goal"}),
        crate::protocol::responses::delegation_fixture(),
    ]);

    let mut unpaired = raw.clone();
    unpaired["input"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"function_call_output","output":"must remain a tool output"}));
    let context = |body| {
        PipelineContext::new(
            crate::protocol::responses::normalize_responses(body).unwrap(),
            None,
        )
    };
    let mut denied = context(unpaired);
    let error = Box::pin(run(&mut denied, &state)).await.unwrap_err();
    assert_eq!(
        error.code.as_deref(),
        Some("responses_native_tools_required")
    );
    assert_eq!(denied.route_attempt_count(), 0);

    let mut malformed = raw.clone();
    malformed["input"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap()["output"] = json!("not a delegation");
    let mut denied = context(malformed);
    let error = Box::pin(run(&mut denied, &state)).await.unwrap_err();
    assert_eq!(
        error.code.as_deref(),
        Some("responses_native_tools_required")
    );
    assert_eq!(denied.route_attempt_count(), 0);

    let mut ctx = context(raw.clone());
    Box::pin(run(&mut ctx, &state)).await.unwrap();
    assert_eq!(ctx.candidates.len(), 1);
    assert_eq!(ctx.candidates[0].provider_account_id, "chatgpt");
    assert!(captured.lock().unwrap().is_empty());
    tokio::time::timeout(Duration::from_secs(8), async {
        let output = Box::pin(crate::pipeline::stage_send::run(&mut ctx, &state))
            .await
            .unwrap();
        let crate::pipeline::PipelineOutput::Sse(mut stream) = output else {
            panic!("expected native Responses SSE");
        };
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            bytes.extend_from_slice(&chunk.unwrap());
        }
        assert!(String::from_utf8(bytes)
            .unwrap()
            .contains("response.completed"));
    })
    .await
    .unwrap();
    assert_eq!(ctx.route_attempt_count(), 1);
    // Before the fix either of these valid wire changes excluded this route.
    let mut expected = raw.clone();
    expected["input"][3].as_object_mut().unwrap().remove("id");
    expected["input"][4]["arguments"] = json!(raw["input"][4]["arguments"].to_string());
    assert_ne!(raw["input"], expected["input"]);
    assert_eq!(*captured.lock().unwrap(), [expected]);
    server.abort();
    let _ = server.await;
}

#[test]
fn dots_desktop_bridge_filters_on_the_pinned_billing_row_and_preserves_protocol_error() {
    {
        let mut ctx = desktop_context();
        let candidates = || {
            let good = candidate();
            let mut other = good.clone();
            other.payload.credential_id = Some("dots-0".into());
            vec![other, good]
        };
        let filter = |ctx: &mut PipelineContext| {
            super::super::dots::retain_native_tools(
                ctx,
                candidates(),
                Some(vec!["other", "pinned"]),
                Some(&pin()),
            )
        };
        let (kept, rows) = filter(&mut ctx).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].payload.credential_id.as_deref(), Some("dots-7"));
        assert_eq!(rows.unwrap(), ["pinned"]);
        assert_eq!(ctx.route_attempt_count(), 0);
        ctx.canonical_req.raw_body["include"] = json!(["file_search_call.results"]);
        let error = filter(&mut ctx).unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
        assert!(error.message.contains("`include`"));
    }
}

#[test]
fn dots_reasoning_preflight_preserves_namespaces_without_reenabling_disabled_accounts() {
    crate::protocol::dots::TEST_DESKTOP_TOOLS.sync_scope(true, || {
        let mut ctx = desktop_context();
        ctx.canonical_req.raw_body["input"]
            .as_array_mut()
            .unwrap()
            .extend([
                json!({"type":"reasoning","id":"rs_resp_dots_fixture_0","status":"completed",
                "summary":[{"type":"summary_text","text":"public summary"}]}),
                json!({"role":"user","content":"next"}),
            ]);
        ctx.canonical_req =
            crate::protocol::responses::normalize_responses(ctx.canonical_req.raw_body.clone())
                .unwrap();
        super::super::dots::validate_native_tools(
            &candidate().payload,
            &ctx.canonical_req,
            "actual-model",
        )
        .unwrap();

        let mut doc = serde_json::to_value(store().snapshot().document()).unwrap();
        doc["providers"][0]["credentials"][7]["enabled"] = json!(false);
        let routes = RouteConfigStore::from_document(serde_json::from_value(doc).unwrap()).unwrap();
        let snapshot = routes.snapshot();
        let constraint = snapshot.account_group_constraint(None).unwrap();
        let result = snapshot.resolve_candidates_admitted_with_preferred(
            Some("public-model"),
            &constraint,
            &|_, _, _| true,
            false,
            Some(&("dots-account".into(), "dots-7".into())),
        );
        assert!(!result.candidates.is_empty());
        assert!(result.candidates.iter().all(|candidate| candidate
            .payload
            .credential_id
            .as_deref()
            != Some("dots-7")));
        let error = super::super::dots::retain_native_tools::<()>(
            &mut ctx,
            result.candidates,
            None,
            Some(&pin()),
        )
        .unwrap_err();
        assert_eq!(
            error.code.as_deref(),
            Some("dots_continuation_route_unavailable")
        );
        assert_eq!(ctx.route_attempt_count(), 0);
    });
}

#[test]
fn dots_route_pin_rejects_account_credential_adapter_model_and_policy_drift() {
    let ctx = context();
    let good = candidate();
    let mut candidates = vec![good.clone()];
    super::super::dots::retain(&ctx, &mut candidates, &pin()).unwrap();
    for field in ["provider", "credential", "adapter", "model"] {
        let mut bad = good.clone();
        match field {
            "provider" => bad.provider_account_id = "other".into(),
            "credential" => bad.payload.credential_id = Some("dots-0".into()),
            "adapter" => bad.adapter = "openai_compatible".into(),
            _ => bad.upstream_model = Some("different-model".into()),
        }
        let error = super::super::dots::retain(&ctx, &mut vec![bad], &pin()).unwrap_err();
        assert_eq!(error.http_status, Some(409), "{field}");
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
    }
    let mut denied = context();
    denied.route_policy_config = Some(
        serde_json::from_value(json!({
            "allowedProviderAccountIds":["other"]
        }))
        .unwrap(),
    );
    assert!(super::super::dots::retain(&denied, &mut vec![good], &pin()).is_err());
}

#[test]
fn dots_hosted_pin_preserves_billing_projection_alignment() {
    let mut ctx = context();
    let good = candidate();
    let mut wrong = good.clone();
    wrong.payload.credential_id = Some("dots-0".into());
    ctx.candidates = vec![wrong, good];
    ctx.projected_access_candidates = ["source-other", "source-pinned"]
        .iter()
        .map(|source| crate::db::ProjectedPlatformAccessRow {
            requesting_access_key_id: "caller".into(),
            source_access_key_id: (*source).into(),
            platform_access_id: format!("access-{source}"),
            provider_account_id: "dots-account".into(),
            model_code: "public-model".into(),
            endpoint_kind: "responses".into(),
            upstream_model: Some("actual-model".into()),
            platform_tier: "high".into(),
            operator_weight: 100,
            routing_priority: 10,
        })
        .collect();
    super::super::dots::retain_projected(&mut ctx, &pin()).unwrap();
    assert_eq!(ctx.candidates.len(), 1);
    assert_eq!(
        ctx.candidates[0].payload.credential_id.as_deref(),
        Some("dots-7")
    );
    assert_eq!(ctx.projected_access_candidates.len(), 1);
    assert_eq!(
        ctx.projected_access_candidates[0].source_access_key_id,
        "source-pinned"
    );
}

#[test]
fn dots_preferred_pin_survives_eight_account_round_robin_without_bypassing_membership() {
    let routes = store();
    let snapshot = routes.snapshot();
    let constraint = snapshot.account_group_constraint(None).unwrap();
    for _ in 0..16 {
        let result = snapshot.resolve_candidates_admitted_with_preferred(
            Some("public-model"),
            &constraint,
            &|_, _, _| true,
            false,
            Some(&("dots-account".into(), "dots-7".into())),
        );
        let mut candidates = result.candidates;
        super::super::dots::retain(&context(), &mut candidates, &pin()).unwrap();
        assert!(candidates
            .iter()
            .all(|c| c.payload.credential_id.as_deref() == Some("dots-7")));
    }
    let result = snapshot.resolve_candidates_admitted_with_preferred(
        Some("public-model"),
        &constraint,
        &|_, credential, _| credential != "dots-7",
        false,
        Some(&("dots-account".into(), "dots-7".into())),
    );
    assert!(
        super::super::dots::retain(&context(), &mut result.candidates.clone(), &pin()).is_err()
    );
}

#[cfg(feature = "line-dots-cloud-session-api")]
#[tokio::test]
async fn dots_missing_continuation_fails_route_before_candidate_database_or_balance_reservation() {
    let state = make_state_with_route_store(store());
    let mut ctx = context();
    ctx.canonical_req.previous_response_id = Some("resp_dots_missing".into());
    ctx.canonical_req.raw_body["previous_response_id"] = json!("resp_dots_missing");
    ctx.session = Some(crate::auth::session::AuthenticatedSession {
        project_id: "project".into(),
        tenant_id: "tenant".into(),
        api_key_id: None,
        user_id: None,
        credential_ref: None,
        scopes: vec![],
        user_credential_id: None,
        access_key_id: Some("hosted-key".into()),
        access_key_kind: Some("auto_route".into()),
    });
    let error = Box::pin(run(&mut ctx, &state)).await.unwrap_err();
    assert_eq!(error.code.as_deref(), Some("dots_continuation_missing"));
    assert_eq!(error.http_status, Some(409));
    assert!(ctx.candidates.is_empty());
    assert!(ctx.quota_credential_id.is_none());
    assert_eq!(ctx.quota_pre_deducted_tokens, 0);
}

#[cfg(feature = "family-openai-compatible-official-api")]
#[tokio::test]
async fn dots_malformed_reasoning_cannot_cold_start_on_another_provider() {
    let routes = RouteConfigStore::from_document(
        serde_json::from_value(json!({
            "providers":[{"id":"other","adapter":"openai_compatible","api_key":"fixture",
            "base_url":"https://loopback.invalid","supported_models":["public-model"]}]
        }))
        .unwrap(),
    )
    .unwrap();
    let state = make_state_with_route_store(routes);
    for receipt in [
        json!({"type":"reasoning","id":"rs_resp_dots_fixture_0","status":"incomplete","summary":[]}),
        json!({"type":"reasoning","id":"rs_resp_dots_fixture_0","summary":[{"type":"output_text","text":"bad"}]}),
        json!({"type":"reasoning","id":format!("rs_resp_dots_{}", "x".repeat(129)),"summary":[]}),
        json!({"type":"reasoning","id":"rs_resp_dots_fixture_0","summary":[{"type":"summary_text","text":"x".repeat(1024*1024+1)}]}),
    ] {
        for suffix in [
            vec![],
            vec![json!({
                "type":"reasoning","id":"rs_resp_dots_valid_0","summary":[]
            })],
        ] {
            let mut input = vec![receipt.clone()];
            input.extend(suffix);
            input.push(json!({"role":"user","content":"next"}));
            let request = crate::protocol::responses::normalize_responses(json!({
                "model":"public-model","input":input
            }))
            .unwrap();
            let mut ctx = PipelineContext::new(request, Some("synthetic-caller".into()));
            let error = Box::pin(run(&mut ctx, &state)).await.unwrap_err();
            assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
            assert!(!error.retryable);
            assert!(ctx.candidates.is_empty());
            assert_eq!(ctx.route_attempt_count(), 0);
            assert_eq!(ctx.quota_pre_deducted_tokens, 0);
        }
    }
}
