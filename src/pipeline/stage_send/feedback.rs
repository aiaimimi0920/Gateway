//! Candidate feedback ownership.
use super::*;

/// Determine the AIMD failure kind from the error.
pub(super) fn classify_failure_kind(e: &GatewayError) -> FailureKind {
    if e.kind == crate::error::ErrorKind::RateLimit {
        FailureKind::RateLimited
    } else {
        FailureKind::General
    }
}

/// Return `true` when the error hint suggests we should try the next candidate.
pub(super) fn should_try_next_candidate(e: &GatewayError) -> bool {
    if e.code.as_deref() == Some("rate_limit_admission_indeterminate") {
        return false;
    }
    // Pre-origin connect failures never delivered bytes to this candidate; switch cleanly.
    if e.native_connect_retry_allowed() {
        return true;
    }
    // A local capacity wait prohibits this send, not another already-authorized
    // account. Keep Retry timing for the caller without reopening same-account retry.
    if e.kind == crate::error::ErrorKind::ModelCapacity
        && matches!(e.fallback_hint, FallbackHint::Retry { .. })
    {
        return true;
    }
    match &e.fallback_hint {
        FallbackHint::FallbackProvider { .. } => true,
        FallbackHint::Retry { .. } => e.retryable,
        FallbackHint::Abort { .. } => false,
        FallbackHint::DowngradeModel { .. } => false,
    }
}

pub(super) fn should_record_provider_failure(error: &GatewayError) -> bool {
    error.native_transport.is_none()
        && !crate::protocol::gemini::shared::is_browser_challenge(error.code.as_deref())
        && !crate::protocol::sap_aicore::errors::neutral(error)
        && !crate::protocol::dots::local_neutral(error)
        && !crate::upstream::vercel_credit_guard::local_denial(error)
        && !crate::upstream::cloudflare_neuron_guard::local_denial(error)
        && error.request_budget_stop_reason().is_none()
        && error.kind != crate::error::ErrorKind::ModelCapacity
        && !crate::error::is_provider_capability_unsupported(error)
        && !matches!(
            error.code.as_deref(),
            Some(
                "rate_limit_admission_indeterminate"
                    | "websocket_reconnect_required"
                    | "previous_response_not_found"
                    | "upstream_credential_unavailable"
                    | "gateway_network_unstable"
                    | "capacity_backoff_registry_full"
                    | "provider_capability_unsupported"
            )
        )
}

fn is_gemini_canvas_video_quota_passthrough_adapter(adapter: &str) -> bool {
    matches!(
        adapter,
        "gemini_canvas_compatible"
            | "gemini_canvas_web_reverse_compatible"
            | "gemini_canvas_program_web_reverse_compatible"
    )
}

pub(super) fn retry_policy_for_request(
    req: &crate::protocol::canonical::CanonicalRelayRequest,
    payload: &crate::routing::candidate::ProviderAccountPayload,
) -> RetryPolicy {
    let mut policy = RetryPolicy::default();
    if !super::super::request_budget::replay_safe(req) {
        policy.max_retries = 0;
    }
    if payload.adapter == "gemini_canvas_web_reverse_compatible"
        || (matches!(
            payload.adapter.as_str(),
            "gemini_web_compatible" | "gemini_web_reverse_modular_compatible"
        ) && matches!(
            req.endpoint_kind,
            EndpointKind::AudioSpeech
                | EndpointKind::ImagesGenerations
                | EndpointKind::ImagesEdits
                | EndpointKind::MusicGenerations
                | EndpointKind::VideosGenerations
        ))
        || (payload.adapter == "gemini_canvas_program_web_reverse_compatible"
            && matches!(req.endpoint_kind, EndpointKind::ChatCompletions))
    {
        // Host generations have no idempotency key: a lost response does not prove
        // that Google did not generate. Program text already owns handle recovery.
        policy.max_retries = 0;
    }
    if payload.adapter == "gemini_canvas_compatible"
        && matches!(req.endpoint_kind, EndpointKind::ImagesEdits)
    {
        policy.max_retries = 0;
    }
    if is_gemini_canvas_video_quota_passthrough_adapter(payload.adapter.as_str())
        && matches!(req.endpoint_kind, EndpointKind::VideosGenerations)
    {
        policy.retryable_statuses.retain(|status| *status != 429);
    }
    if payload.adapter == "udio_compatible"
        && matches!(
            req.endpoint_kind,
            EndpointKind::ImagesGenerations
                | EndpointKind::MusicGenerations
                | EndpointKind::VideosGenerations
        )
    {
        policy.retryable_statuses.retain(|status| *status != 429);
    }
    policy
}

pub(super) fn spawn_record_provider_success(
    state: Arc<AppState>,
    provider_account_id: String,
    provider_credential_id: Option<String>,
) {
    tokio::spawn(async move {
        if let Err(error) = provider_runtime::record_provider_candidate_success(
            &state,
            &provider_account_id,
            provider_credential_id.as_deref(),
        )
        .await
        {
            warn!(
                provider = %provider_account_id,
                error = %error,
                "failed to persist provider success"
            );
        }
    });
}

pub(super) fn spawn_record_provider_failure(
    started: std::time::Instant,
    state: Arc<AppState>,
    provider_account_id: String,
    provider_credential_id: Option<String>,
    route_policy_config: Option<crate::db::GatewayRoutePolicyConfig>,
    message: String,
) {
    tokio::spawn(async move {
        let _health_update = state.lifecycle.health_control.gate.lock().await;
        if !state
            .lifecycle
            .health_control
            .feedback_allowed(&provider_account_id, started)
            || state.lifecycle.model_circuits.network_blocked()
            || crate::routing::model_circuit::health_control::is_transport_message(&message)
        {
            return;
        }
        if let Err(error) = provider_runtime::record_provider_candidate_failure(
            &state,
            &provider_account_id,
            provider_credential_id.as_deref(),
            route_policy_config.as_ref(),
            &message,
        )
        .await
        {
            warn!(
                provider = %provider_account_id,
                error = %error,
                "failed to persist provider failure"
            );
        }
    });
}

pub(super) fn observe_provider_attempt_metric(
    metrics: &GatewayMetrics,
    provider: &str,
    model: &str,
    observation: RetryAttemptObservation<'_>,
) {
    if observation.is_retry {
        metrics.observe_reliability_event(ReliabilityEvent::Retry, Some("same_candidate"));
    }
    let (success, failure_class) = if observation.succeeded {
        (true, None)
    } else {
        let failure_class = observation
            .error
            .map(|error| {
                if error.code.as_deref() == Some("attempt_cancelled") {
                    return "cancelled";
                }
                if error.native_transport.is_some() {
                    return "native_network";
                }
                classify_provider_failure(
                    error.http_status,
                    error.code.as_deref(),
                    Some(error.message.as_str()),
                )
                .class_name()
            })
            .or(Some("unknown"));
        (false, failure_class)
    };
    metrics.observe_provider_outcome(ProviderMetricOutcome {
        provider,
        model: Some(model),
        success,
        latency_ms: observation.latency_ms,
        failure_class,
    });
}

pub(super) fn observe_provider_result_metric<T>(
    metrics: &GatewayMetrics,
    provider: &str,
    model: &str,
    result: &Result<T, GatewayError>,
    latency_ms: u64,
) {
    observe_provider_attempt_metric(
        metrics,
        provider,
        model,
        RetryAttemptObservation {
            succeeded: result.is_ok(),
            latency_ms,
            error: result.as_ref().err(),
            is_retry: false,
        },
    );
}

pub(super) fn observe_fallback_metric(metrics: &GatewayMetrics, error: &GatewayError) {
    let reason = classify_provider_failure(
        error.http_status,
        error.code.as_deref(),
        Some(&error.message),
    );
    metrics.observe_reliability_event(ReliabilityEvent::Fallback, Some(reason.class_name()));
}

pub(super) fn observe_provider_stream_metric(
    metrics: &GatewayMetrics,
    provider: &str,
    model: &str,
    stream: &crate::upstream::stream::StreamMetrics,
    success: bool,
) {
    use crate::upstream::stream::StreamTermination;
    let failure_class = match stream.termination {
        Some(StreamTermination::Cancelled) => Some("cancelled"),
        Some(StreamTermination::Interrupted) => Some("stream_interrupted"),
        _ if !success => Some("unknown"),
        _ => None,
    };
    metrics.observe_provider_outcome_with_ttft(
        ProviderMetricOutcome {
            provider,
            model: Some(model),
            success,
            latency_ms: stream.total_duration_ms,
            failure_class,
        },
        stream.first_token_latency_ms,
    );
}

pub(super) fn observe_provider_success_metric(
    metrics: &GatewayMetrics,
    provider: &str,
    model: &str,
    latency_ms: u64,
) {
    metrics.observe_provider_outcome(ProviderMetricOutcome {
        provider,
        model: Some(model),
        success: true,
        latency_ms,
        failure_class: None,
    });
}

pub(super) fn observe_provider_failure_metric(
    metrics: &GatewayMetrics,
    provider: &str,
    model: &str,
    latency_ms: u64,
    message: &str,
) {
    let classification = classify_provider_failure(None, None, Some(message));
    metrics.observe_provider_outcome(ProviderMetricOutcome {
        provider,
        model: Some(model),
        success: false,
        latency_ms,
        failure_class: Some(classification.class_name()),
    });
}
