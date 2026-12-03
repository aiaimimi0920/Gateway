use super::*;

#[test]
fn streaming_endpoint_policy_preserves_conversation_and_nonstream_routes() {
    for endpoint in [
        EndpointKind::Embeddings,
        EndpointKind::ImagesGenerations,
        EndpointKind::ImagesEdits,
        EndpointKind::MusicGenerations,
        EndpointKind::VideosGenerations,
        EndpointKind::AudioTranscriptions,
        EndpointKind::AudioSpeech,
        EndpointKind::Search,
        EndpointKind::Fetch,
        EndpointKind::ResearchCreate,
        EndpointKind::ResearchList,
        EndpointKind::ResearchGet,
        EndpointKind::CreditsBalance,
        EndpointKind::SystemOne,
    ] {
        let mut req = make_req(ProtocolFamily::OpenAi, endpoint);
        assert!(endpoint_policy::validate_streaming(&req).is_ok());
        req.stream = true;
        let error = endpoint_policy::validate_streaming(&req).unwrap_err();
        assert_eq!(error.http_status, Some(400));
        assert_eq!(
            error.message,
            "This endpoint does not support streaming responses"
        );
    }
    for endpoint in [
        EndpointKind::ChatCompletions,
        EndpointKind::Completions,
        EndpointKind::Messages,
        EndpointKind::Responses,
    ] {
        let mut req = make_req(ProtocolFamily::OpenAi, endpoint);
        for stream in [false, true] {
            req.stream = stream;
            assert!(endpoint_policy::validate_streaming(&req).is_ok());
        }
    }
}

#[test]
fn ordinary_web_media_are_single_attempt_but_chat_is_unchanged() {
    for adapter in [
        "gemini_web_compatible",
        "gemini_web_reverse_modular_compatible",
    ] {
        let candidate = make_candidate(adapter);
        for endpoint in [
            EndpointKind::AudioSpeech,
            EndpointKind::ImagesGenerations,
            EndpointKind::ImagesEdits,
            EndpointKind::MusicGenerations,
            EndpointKind::VideosGenerations,
        ] {
            let req = make_req(ProtocolFamily::OpenAi, endpoint);
            assert_eq!(
                retry_policy_for_request(&req, &candidate.payload).max_retries,
                0
            );
        }
        let req = make_req(ProtocolFamily::OpenAi, EndpointKind::ChatCompletions);
        assert_eq!(
            retry_policy_for_request(&req, &candidate.payload).max_retries,
            2
        );
    }
}

#[test]
fn canvas_host_generation_is_never_replayed_by_the_provider_retry_loop() {
    let candidate = make_candidate("gemini_canvas_web_reverse_compatible");
    for endpoint in [
        EndpointKind::ChatCompletions,
        EndpointKind::ImagesGenerations,
        EndpointKind::ImagesEdits,
        EndpointKind::AudioSpeech,
        EndpointKind::MusicGenerations,
        EndpointKind::VideosGenerations,
    ] {
        let req = make_req(ProtocolFamily::OpenAi, endpoint);
        assert_eq!(
            retry_policy_for_request(&req, &candidate.payload).max_retries,
            0
        );
    }
    let req = make_req(ProtocolFamily::OpenAi, EndpointKind::ChatCompletions);
    let web = make_candidate("gemini_web_reverse_compatible");
    assert_eq!(retry_policy_for_request(&req, &web.payload).max_retries, 2);
}

#[test]
fn capacity_does_not_poison_account_health_or_aimd() {
    let mut error = classify_upstream_error(
        429,
        r#"{"error":{"code":"turn_rate_limit_exceeded","message":"Codex is at capacity, please try again later"}}"#,
        None,
    );
    assert!(!should_record_provider_failure(&error));
    error.retryable = false; // Local backoff: not a real upstream send.
    assert!(
        should_try_next_candidate(&error),
        "eligible sibling fallback remains possible"
    );
    error.fallback_hint = FallbackHint::Abort {
        reason: "budget_exhausted:deadline".into(),
    };
    assert!(!should_try_next_candidate(&error));
    assert!(should_record_provider_failure(&GatewayError::rate_limited(
        "too fast", 5_000
    )));
}

#[test]
fn classify_failure_kind_rate_limit() {
    let e = GatewayError::rate_limited("too fast", 1000);
    assert_eq!(classify_failure_kind(&e), FailureKind::RateLimited);
}

#[test]
fn classify_failure_kind_server_error() {
    let e = GatewayError::server_error("boom");
    assert_eq!(classify_failure_kind(&e), FailureKind::General);
}

#[test]
fn should_try_next_on_server_error() {
    let e = GatewayError::server_error("upstream failed");
    assert!(should_try_next_candidate(&e));
}

#[test]
fn should_not_try_next_on_auth_error() {
    let e = GatewayError::unauthorized("bad creds");
    assert!(!should_try_next_candidate(&e));
}

#[test]
fn should_not_try_next_on_bad_request() {
    let e = GatewayError::bad_request("malformed");
    assert!(!should_try_next_candidate(&e));
}

#[test]
fn should_not_try_next_on_indeterminate_rate_limit_admission() {
    let error = GatewayError::service_unavailable("rate-limit admission result is indeterminate")
        .with_code("rate_limit_admission_indeterminate");

    assert!(!should_try_next_candidate(&error));
}

#[test]
fn indeterminate_rate_limit_admission_is_not_provider_failure_feedback() {
    let error = GatewayError::service_unavailable("rate-limit admission result is indeterminate")
        .with_code("rate_limit_admission_indeterminate");

    assert!(!should_record_provider_failure(&error));
    assert!(should_record_provider_failure(&GatewayError::server_error(
        "upstream unavailable",
    )));
}

#[test]
fn chatgpt_web_escalates_stable_server_failures_with_access_token_only() {
    let candidate = make_candidate("chatgpt_web_reverse_compatible");
    let error = GatewayError::server_error("Internal Server Error");

    assert!(should_escalate_chatgpt_web_to_browser_relay(
        &candidate.payload,
        &error,
    ));
}

#[test]
fn chatgpt_web_request_time_browser_is_allowed_by_default() {
    let candidate = make_candidate("chatgpt_web_reverse_compatible");

    assert!(chatgpt_web_request_time_browser_allowed(&candidate.payload));
}

#[test]
fn chatgpt_web_request_time_browser_can_be_disabled_by_bool_payload_flag() {
    let mut candidate = make_candidate("chatgpt_web_reverse_compatible");
    let mut extra_body = HashMap::new();
    extra_body.insert(
        "requestTimeBrowserAllowed".to_string(),
        serde_json::json!(false),
    );
    candidate.payload.extra_body = Some(extra_body);

    assert!(!chatgpt_web_request_time_browser_allowed(
        &candidate.payload
    ));
}

#[test]
fn chatgpt_web_request_time_browser_can_be_disabled_by_mode_payload_flag() {
    let mut candidate = make_candidate("chatgpt_web_reverse_compatible");
    let mut extra_body = HashMap::new();
    extra_body.insert(
        "requestTimeBrowserMode".to_string(),
        serde_json::json!("pure_http_only"),
    );
    candidate.payload.extra_body = Some(extra_body);

    assert!(!chatgpt_web_request_time_browser_allowed(
        &candidate.payload
    ));
}

#[test]
fn chatgpt_web_browser_fallback_forbidden_error_is_explicit() {
    let error = chatgpt_web_browser_fallback_forbidden_error(&GatewayError::server_error(
        "Internal Server Error",
    ));

    assert_eq!(
        error.code.as_deref(),
        Some("chatgpt_web_request_time_browser_forbidden")
    );
    assert!(error.message.contains("pure HTTP"));
}

#[test]
fn chatgpt_web_disabled_browser_keeps_upstream_cause_before_policy() {
    let mut original = GatewayError::service_unavailable(
        "ChatGPT Web reverse upstream failure: stage=requirements upstream_status=403. Browser challenge.",
    )
    .with_code("chatgpt_web_browser_challenge_required");
    original.http_status = Some(403);
    let error = chatgpt_web_browser_fallback_forbidden_error(&original);

    assert_eq!(
        error.http_status,
        Some(503),
        "local availability status is not upstream auth"
    );
    assert!(
        error.message.starts_with(&original.message),
        "cause must precede fallback policy"
    );
    assert!(error.message.contains("upstream_status=403"));
    assert!(error
        .message
        .contains("original_code=chatgpt_web_browser_challenge_required"));
}

#[test]
fn chatgpt_web_disabled_browser_reports_status_without_stage_metadata() {
    let original =
        GatewayError::unauthorized("Session is invalid.").with_code("chatgpt_web_session_invalid");
    let error = chatgpt_web_browser_fallback_forbidden_error(&original);
    assert!(error.message.contains("upstream_status=401"));
    assert!(error
        .message
        .contains("original_code=chatgpt_web_session_invalid"));
}

#[test]
fn chatgpt_web_escalates_stable_server_failures_with_cookie_only_runtime() {
    let mut candidate = make_candidate("chatgpt_web_reverse_compatible");
    candidate.payload.api_key = String::new();
    candidate.payload.headers.insert(
        "Cookie".to_string(),
        "__Secure-next-auth.session-token=abc; cf_clearance=def".to_string(),
    );
    let error = GatewayError::server_error("Internal Server Error");

    assert!(should_escalate_chatgpt_web_to_browser_relay(
        &candidate.payload,
        &error,
    ));
}

#[test]
fn chatgpt_web_does_not_escalate_stable_server_failures_without_runtime_seed() {
    let mut candidate = make_candidate("chatgpt_web_reverse_compatible");
    candidate.payload.api_key = String::new();
    let error = GatewayError::server_error("Internal Server Error");

    assert!(!should_escalate_chatgpt_web_to_browser_relay(
        &candidate.payload,
        &error,
    ));
}

#[test]
fn retry_policy_for_udio_media_excludes_rate_limit_retries() {
    let req = make_req(ProtocolFamily::OpenAi, EndpointKind::ImagesGenerations);
    let candidate = make_candidate("udio_compatible");

    let policy = retry_policy_for_request(&req, &candidate.payload);

    assert!(!policy.retryable_statuses.contains(&429));
    assert!(policy.retryable_statuses.contains(&500));
}

#[test]
fn retry_policy_for_standard_chat_keeps_rate_limit_retries() {
    let req = make_req(ProtocolFamily::OpenAi, EndpointKind::ChatCompletions);
    let candidate = make_candidate("openai_compatible");

    let policy = retry_policy_for_request(&req, &candidate.payload);

    assert!(policy.retryable_statuses.contains(&429));
}

#[test]
fn retry_policy_for_gemini_canvas_image_edits_disables_provider_retries() {
    let req = make_req(ProtocolFamily::OpenAi, EndpointKind::ImagesEdits);
    let candidate = make_candidate("gemini_canvas_compatible");

    let policy = retry_policy_for_request(&req, &candidate.payload);

    assert_eq!(policy.max_retries, 0);
}

#[test]
fn retry_policy_for_gemini_canvas_program_chat_disables_provider_retries() {
    let req = make_req(ProtocolFamily::OpenAi, EndpointKind::ChatCompletions);
    let candidate = make_candidate("gemini_canvas_program_web_reverse_compatible");

    let policy = retry_policy_for_request(&req, &candidate.payload);

    assert_eq!(policy.max_retries, 0);
}

#[test]
fn retry_policy_for_gemini_canvas_program_video_excludes_rate_limit_retries() {
    let req = make_req(ProtocolFamily::OpenAi, EndpointKind::VideosGenerations);
    let candidate = make_candidate("gemini_canvas_program_web_reverse_compatible");

    let policy = retry_policy_for_request(&req, &candidate.payload);

    assert!(!policy.retryable_statuses.contains(&429));
    assert!(policy.retryable_statuses.contains(&500));
}

#[test]
fn retry_policy_for_gemini_canvas_browser_video_excludes_rate_limit_retries() {
    let req = make_req(ProtocolFamily::OpenAi, EndpointKind::VideosGenerations);
    let candidate = make_candidate("gemini_canvas_web_reverse_compatible");

    let policy = retry_policy_for_request(&req, &candidate.payload);

    assert!(!policy.retryable_statuses.contains(&429));
}

#[test]
fn capability_refusal_advances_tool_conversation_and_skips_same_provider_siblings() {
    let mixed_403 = concat!(
        r#"{"error":{"message":"Image generation is not enabled for this group","type":"permission_error"}}"#,
        "event: response.failed\ndata: {\"type\":\"response.failed\",\"sequence_number\":0,\"response\":{\"id\":\"resp_52b3a2\",\"error\":{\"message\":\"Image generation is not enabled for this group\",\"code\":\"permission_error\"}}}\n\n"
    );
    let error = classify_upstream_error(403, mixed_403, Some("custom-api-2"));
    assert_eq!(
        error.code.as_deref(),
        Some("provider_capability_unsupported")
    );
    assert!(should_try_next_candidate(&error));
    assert!(!should_record_provider_failure(&error));

    let mut req = make_req(ProtocolFamily::OpenAi, EndpointKind::Responses);
    req.stream = true;
    req.previous_response_id = Some("resp_prev".into());
    req.tools.push(CanonicalTool {
        tool_type: "image_generation".into(),
        name: None,
        description: None,
        input_schema: None,
        raw: HashMap::new(),
    });
    let mut ctx = crate::pipeline::PipelineContext::new(req.clone(), None);
    ctx.explicit_fallback_provider_ids = vec!["custom-api-2".into(), "bitwiseplus-api".into()];

    let mut c1 = make_candidate("openai_compatible");
    c1.provider_account_id = "custom-api-2".into();
    c1.provider_credential_id = Some("cred-1".into());
    let mut c2 = c1.clone();
    c2.provider_credential_id = Some("cred-2".into());
    let mut c3 = make_candidate("openai_compatible");
    c3.provider_account_id = "bitwiseplus-api".into();
    c3.provider_credential_id = Some("cred-a".into());
    let candidates = vec![c1.clone(), c2.clone(), c3];

    let mut hop_budget = model_fallback::HopBudget::default();
    assert!(hop_budget.enter(&mut ctx, &candidates, 0).unwrap());
    ctx.request_budget.begin_attempt().unwrap();
    ctx.attempted_provider_ids
        .lock()
        .push("custom-api-2".into());
    assert_eq!(ctx.request_budget.remaining_attempts(), 0);

    let advanced = hop_budget
        .advance_or_abort_attempt(&ctx, &candidates, 0, true, AttemptError::Next(error))
        .unwrap();
    assert_eq!(ctx.request_budget.remaining_attempts(), 1);
    assert!(
        !hop_budget.enter(&mut ctx, &candidates, 1).unwrap(),
        "sibling credential on custom-api-2 should be skipped when bitwiseplus-api is eligible"
    );
    assert!(
        hop_budget.enter(&mut ctx, &candidates, 2).unwrap(),
        "bitwiseplus-api should receive the granted fallback slot"
    );

    // Single-provider pool retains sibling credentials in case another key belongs to an enabled group.
    let single_pool = vec![c1, c2];
    let mut single_ctx = crate::pipeline::PipelineContext::new(req, None);
    single_ctx.request_budget.begin_attempt().unwrap();
    let mut single_hop = model_fallback::HopBudget::default();
    single_hop
        .advance_or_abort_attempt(
            &single_ctx,
            &single_pool,
            0,
            true,
            AttemptError::Next(advanced),
        )
        .unwrap();
    assert!(single_hop.enter(&mut single_ctx, &single_pool, 1).unwrap());
}

#[test]
fn model_fallback_only_promotes_structured_sent_model_not_found_to_next_hop() {
    let mut ctx = crate::pipeline::PipelineContext::new(
        make_req(ProtocolFamily::OpenAi, EndpointKind::ChatCompletions),
        None,
    );
    let primary = make_candidate("openai_compatible");
    let mut fallback = primary.clone();
    fallback.model_fallback_hop = 1;
    let candidates = [primary.clone(), primary, fallback];
    let mut hops = model_fallback::HopBudget::default();
    ctx.request_budget.begin_attempt().unwrap();
    let plain = classify_upstream_error(404, "Not Found", Some("fixture"));
    let structured = classify_upstream_error(
        404,
        r#"{"error":{"code":"model_not_found","message":"Model not found"}}"#,
        Some("fixture"),
    );
    assert!(hops
        .advance_or_abort_attempt(&ctx, &candidates, 0, true, AttemptError::Stop(plain))
        .is_err());
    assert!(hops
        .advance_or_abort_attempt(
            &ctx,
            &candidates,
            0,
            false,
            AttemptError::Stop(structured.clone()),
        )
        .is_err());
    hops.advance_or_abort_attempt(&ctx, &candidates, 0, true, AttemptError::Stop(structured))
        .unwrap();
    assert!(!hops.enter(&mut ctx, &candidates, 1).unwrap());
    assert!(hops.enter(&mut ctx, &candidates, 2).unwrap());
}

#[test]
fn model_fallback_account_grant_does_not_leak_between_hops() {
    let mut ctx = crate::pipeline::PipelineContext::new(
        make_req(ProtocolFamily::OpenAi, EndpointKind::ChatCompletions),
        None,
    );
    ctx.attempted_provider_ids.lock().push("primary".into());
    ctx.model_fallback_provider_ids = vec![vec![], vec!["backup".into()]];
    let mut candidate = make_candidate("openai_compatible");
    candidate.provider_account_id = "backup".into();
    for (hop, allowed) in [(0, false), (1, false), (2, true)] {
        candidate.model_fallback_hop = hop;
        assert_eq!(
            model_fallback::candidate_send_authorized(&ctx, &candidate),
            allowed
        );
    }
}

#[test]
fn capability_memo_skips_to_an_explicitly_authorized_provider() {
    let mut req = make_req(ProtocolFamily::OpenAi, EndpointKind::Responses);
    req.requested_model = Some("memo-authorization-regression".into());
    req.tools.push(CanonicalTool {
        tool_type: "image_generation".into(),
        name: None,
        description: None,
        input_schema: None,
        raw: HashMap::new(),
    });
    let mut ctx = crate::pipeline::PipelineContext::new(req, None);
    let mut first = make_candidate("openai_compatible");
    first.provider_account_id = "memo-primary".into();
    first.upstream_model = ctx.canonical_req.requested_model.clone();
    let mut next = first.clone();
    next.provider_account_id = "memo-explicit".into();
    crate::routing::capability_memo::remember(
        &first.provider_account_id,
        first.upstream_model.as_deref().unwrap(),
        &ctx.canonical_req,
    );
    let candidates = [first, next];
    let hops = model_fallback::HopBudget::default();
    assert!(hops.enter(&mut ctx, &candidates, 0).unwrap());
    ctx.explicit_fallback_provider_ids
        .push("memo-explicit".into());
    assert!(!hops.enter(&mut ctx, &candidates, 0).unwrap());
    assert_eq!(ctx.unsent_fallback_origin.as_deref(), Some("memo-primary"));
    assert!(hops.enter(&mut ctx, &candidates, 1).unwrap());
}
