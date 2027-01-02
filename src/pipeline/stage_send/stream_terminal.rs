//! The sole public stream success/failure owner, shared by ordinary and cooperative catalog streams.
use super::*;
#[path = "stream_diagnostics.rs"]
mod diagnostics;
pub(in super::super) struct Owner {
    pub stream: ByteStream,
    pub permit: Option<crate::concurrency::aimd::ConcurrencyPermit>,
    pub usage: Option<UsageHandle>,
    pub native_semantics: Option<Arc<std::sync::Mutex<Option<String>>>>,
    pub model: String,
    pub route_policy_config: Option<crate::db::GatewayRoutePolicyConfig>,
    pub controller: Arc<crate::concurrency::aimd::AimdController>,
    pub gate: stage_rate_limit::ProviderAttemptGate,
    pub started_at: Instant,
    pub legacy_lease: Option<freebuff::FreeBuffLeaseHandle>,
    pub terminal: Option<Arc<std::sync::atomic::AtomicBool>>,
}
pub(in super::super) fn track(
    ctx: &PipelineContext,
    state: &Arc<AppState>,
    candidate: &crate::routing::candidate::RouteCandidate,
    owner: Owner,
) -> TrackedStream<StreamError<rquest::Error>> {
    let Owner {
        stream: byte_stream,
        permit,
        usage: stream_usage_handle,
        native_semantics,
        model,
        route_policy_config,
        controller,
        gate: terminal_gate,
        started_at: stream_started_at,
        legacy_lease: freebuff_lease_handle,
        terminal,
    } = owner;
    let native_cursor_bedrock = ctx.selected_execution_mode.as_deref() == Some("cursor_remote")
        && ctx.canonical_req.protocol_family
            == crate::protocol::canonical::ProtocolFamily::BedrockConverse;
    let sap = crate::protocol::sap_aicore::owns_payload(&candidate.payload);
    let (byte_stream, stream_completion_semantics_handle) = if native_cursor_bedrock {
        (byte_stream, None)
    } else if ctx.canonical_req.endpoint_kind == EndpointKind::Messages
        && (crate::protocol::commandcode::owns_payload(&candidate.payload)
            || crate::protocol::sensenova::owns_payload(&candidate.payload)
            || crate::protocol::amd_radeon::owns_payload(&candidate.payload)
            || crate::protocol::opencode::owns_payload(&candidate.payload))
    {
        let (stream, handle) =
            crate::upstream::stream::tap_messages_completion_with_error(byte_stream);
        (Box::pin(stream) as ByteStream, Some(handle))
    } else if let Some(observe) =
        responses_wire::observer(&candidate.payload, ctx.canonical_req.endpoint_kind)
    {
        let (stream, handle) = crate::upstream::stream::tap_native_responses_completion_with_error(
            byte_stream,
            observe,
        );
        (Box::pin(stream) as ByteStream, Some(handle))
    } else if is_conversation_endpoint(ctx.canonical_req.endpoint_kind) {
        let (tapped_stream, completion_semantics_handle) =
            tap_sse_completion_semantics_with_error(byte_stream);
        (
            Box::pin(tapped_stream) as ByteStream,
            Some(completion_semantics_handle),
        )
    } else {
        (byte_stream, None)
    };

    // A strict cooperative owner already knows the original finish reason. Do not infer it from a
    // lossy public status (e.g. both length and content_filter become Responses incomplete).
    let stream_completion_semantics_handle =
        native_semantics.or(stream_completion_semantics_handle);

    // Clone the controller Arc so the callback can notify on
    // stream completion.
    let ctrl_for_cb = Arc::clone(&controller);
    let provider_id = candidate.provider_account_id.clone();
    let state_for_cb = Arc::clone(state);
    let route_policy_for_cb = route_policy_config.clone();
    let resolved_model_for_cb = model.clone();
    let tier = (terminal.is_none() && ctx.canonical_req.endpoint_kind == EndpointKind::Responses)
        .then(crate::protocol::responses::service_tier::Report::default);
    let tier_for_cb = tier.clone();
    let mut snapshot = crate::pipeline::stage_finalize::snapshot_request_audit_without_payload(ctx);
    snapshot.traffic = ctx
        .traffic
        .as_ref()
        .and_then(crate::traffic::Meter::handoff);
    let audit_snapshot = Arc::new(snapshot);
    let failure_user_id = ctx.neuro_user_id.clone().or_else(|| {
        ctx.session
            .as_ref()
            .and_then(|session| session.user_id.clone())
    });
    let failure_provider = candidate.adapter.clone();

    let provider_credential_id_for_cb = candidate.provider_credential_id.clone();
    let budget_for_cb = ctx.request_budget.clone();
    let latency_key =
        crate::routing::latency::LatencyKey::for_request(candidate, &ctx.canonical_req);
    let availability = if native_cursor_bedrock {
        None
    } else {
        crate::model_availability::Observation::new(state, ctx)
    };
    let (byte_stream, failure_evidence) = if native_cursor_bedrock {
        (byte_stream, Arc::new(parking_lot::Mutex::new(None)))
    } else {
        diagnostics::observe_with_text(
            byte_stream,
            availability.as_ref().map(|o| o.evidence.clone()),
        )
    };
    // SSE taps precede encoding; native EOF validation must precede the sole success owner.
    let (byte_stream, stream_usage_handle): (ByteStream, _) = if ctx.canonical_req.protocol_family
        == crate::protocol::canonical::ProtocolFamily::BedrockConverse
        && !native_cursor_bedrock
    {
        let (stream, usage) =
            crate::protocol::bedrock_converse::encode_native_stream_with_started_at(
                byte_stream,
                model.clone(),
                ctx.started_at,
            );
        (Box::pin(stream), Some(usage))
    } else {
        (byte_stream, stream_usage_handle)
    };
    // Only the admitted cooperative source owns its deadline/FINISH after handoff.
    let budgeted = if terminal.is_some() {
        byte_stream
    } else {
        Box::pin(ctx.request_budget.constrain_stream(byte_stream)) as ByteStream
    };
    let started = ctx.started_at;
    let budgeted = if crate::pipeline::perf::enabled() {
        let mut decoder = Some(gateway_provider_kit::sse::BoundedSseDecoder::new(64 * 1024));
        Box::pin(budgeted.inspect(move |chunk| {
            if let (Some(d), Ok(bytes)) = (&mut decoder, chunk) {
                match d.push_chunk(bytes) {
                    Ok(frames)
                        if frames.iter().any(|f| {
                            serde_json::from_str::<serde_json::Value>(&f.data)
                                .ok()
                                .is_some_and(|v| crate::pipeline::perf::has_content(&v))
                        }) =>
                    {
                        crate::pipeline::perf::record(
                            crate::pipeline::perf::Stage::Content,
                            started,
                        );
                        decoder = None;
                    }
                    Err(_) => decoder = None,
                    _ => {}
                }
            }
        })) as ByteStream
    } else {
        budgeted
    };
    let observed_stream = diagnostics::observe_errors(budgeted, Arc::clone(&failure_evidence));
    let debug = crate::debug_audit::current();
    let traffic = ctx.traffic.clone();
    let mut tracked = TrackedStream::new_with_started_at_and_error(
        observed_stream,
        stream_started_at,
        move |metrics, success| {
            if success {
                crate::pipeline::perf::record(crate::pipeline::perf::Stage::Eof, started);
            }
            drop(permit);
            let failure = failure_evidence.lock().clone();
            let evidenced_failure = failure.is_some();
            let success = success && !evidenced_failure;
            if let Some(trace) = &debug {
                trace.event("stream_terminal", serde_json::json!({
                    "termination": format!("{:?}", metrics.termination),
                    "success": success, "bytes": metrics.total_bytes, "chunks": metrics.chunk_count,
                    "firstTokenMs": metrics.first_token_latency_ms,
                }), bytes::Bytes::new());
            }
            if success
                && metrics.termination
                    == Some(crate::upstream::stream::StreamTermination::Completed)
            {
                if let (Some(key), Some(ms)) = (latency_key, metrics.first_token_latency_ms) {
                    state_for_cb
                        .routing_latency
                        .record(key, std::time::Duration::from_millis(ms));
                }
            }
            observe_provider_stream_metric(
                global_gateway_metrics(),
                &provider_id,
                &resolved_model_for_cb,
                &metrics,
                success,
            );
            if let Some(lease_handle) = freebuff_lease_handle {
                tokio::spawn(async move {
                    if success {
                        lease_handle.release().await;
                    } else {
                        lease_handle
                            .invalidate("freebuff stream terminated before completion")
                            .await;
                    }
                });
            }
            if success {
                if let Some(obs) = &availability {
                    obs.complete();
                }
                terminal_gate.finish_success();
                state_for_cb.lifecycle.smart_routing.outcome(
                    &provider_id,
                    audit_snapshot
                        .requested_model
                        .as_deref()
                        .unwrap_or_default(),
                    true,
                );
                ctrl_for_cb.on_success();
                spawn_record_provider_success(
                    Arc::clone(&state_for_cb),
                    provider_id.clone(),
                    provider_credential_id_for_cb.clone(),
                );
                let state_for_audit = Arc::clone(&state_for_cb);
                let mut audit_snapshot = Arc::unwrap_or_clone(audit_snapshot);
                audit_snapshot.actual_service_tier = tier_for_cb.and_then(|v| *v.lock());
                let usage = stream_usage_handle.as_ref().and_then(snapshot_tapped_usage);
                if let Some(trace) = &debug {
                    trace.event(
                        "settlement_usage",
                        serde_json::json!(usage),
                        bytes::Bytes::new(),
                    );
                }
                let canonical_completion_semantics = stream_completion_semantics_handle
                    .as_ref()
                    .and_then(snapshot_tapped_completion_semantics);
                if matches!(
                    canonical_completion_semantics.as_deref(),
                    Some("length" | "content_filter")
                ) {
                    if let Some(meter) = &traffic {
                        meter.finish("partial");
                    }
                }
                let finalizer = state_for_audit.track_audit_finalizer();
                tokio::spawn(async move {
                    let _finalizer = finalizer;
                    let _timer =
                        crate::pipeline::perf::span(crate::pipeline::perf::Stage::Finalize);
                    if let Some(obs) = availability {
                        obs.publish(&state_for_audit).await;
                    }
                    crate::pipeline::stage_finalize::run_stream_success(
                        audit_snapshot,
                        usage,
                        canonical_completion_semantics,
                        &state_for_audit,
                    )
                    .await;
                });
            } else {
                let upstream_failed = budget_for_cb.stopped_reason().is_none()
                    && (evidenced_failure
                        || metrics.termination
                            == Some(crate::upstream::stream::StreamTermination::Interrupted));
                let cause = crate::pipeline::stage_finalize::StreamFailureCause::from_observation(
                    budget_for_cb.stopped_reason(),
                    upstream_failed,
                );
                if let Some(meter) = traffic {
                    use crate::pipeline::stage_finalize::StreamFailureCause;
                    meter.stream_failed(matches!(
                        cause,
                        StreamFailureCause::Upstream | StreamFailureCause::Deadline
                    ));
                }
                let classified = failure
                    .as_ref()
                    .and_then(|failure| failure.classified.as_ref());
                if let Some(trace) = &debug {
                    trace.issue("stream_interrupted");
                    trace.event(
                        "interruption",
                        serde_json::json!({"cause":cause.label()}),
                        bytes::Bytes::new(),
                    );
                }
                let sap_indeterminate =
                    sap && classified.is_none_or(crate::protocol::sap_aicore::errors::neutral);
                let failure_message = if sap_indeterminate {
                    crate::protocol::sap_aicore::errors::STREAM_UNVERIFIED.to_owned()
                } else {
                    failure
                        .as_ref()
                        .map(|failure| failure.message.clone())
                        .unwrap_or_else(|| {
                            format!(
                                "stream terminated before completion ({:?}); termination_reason={}",
                                metrics.termination,
                                cause.label()
                            )
                        })
                };
                warn!(req_id = %audit_snapshot.request_id,
                provider = %provider_id, error = %failure_message,
                chunks = metrics.chunk_count, bytes = metrics.total_bytes,
                duration_ms = metrics.total_duration_ms, "stream failed after handoff");
                // Native body failures still finalize/refund as interrupted streams.
                // As before handoff, only typed transport evidence exempts them from
                // account/model penalties; an upstream error string is not evidence.
                if upstream_failed
                    && !sap_indeterminate
                    && !classified.is_some_and(|error| {
                        error.native_transport.is_some()
                            || error.code.as_deref()
                                == Some("freebuff_business_run_journal_unavailable")
                    })
                {
                    if let Some(error) = classified {
                        terminal_gate.finish_error(error);
                    } else {
                        terminal_gate.finish_stream_failure();
                    }
                    terminal_gate.release_failed_sticky();
                    state_for_cb.lifecycle.smart_routing.outcome(
                        &provider_id,
                        audit_snapshot
                            .requested_model
                            .as_deref()
                            .unwrap_or_default(),
                        false,
                    );
                    ctrl_for_cb
                        .on_failure(classified.map_or(FailureKind::General, classify_failure_kind));
                    spawn_record_provider_failure(
                        audit_snapshot.started_at,
                        Arc::clone(&state_for_cb),
                        provider_id.clone(),
                        provider_credential_id_for_cb.clone(),
                        route_policy_for_cb.clone(),
                        failure_message.clone(),
                    );
                }
                terminal_gate.finish_neutral();
                let audit_snapshot = Arc::unwrap_or_clone(audit_snapshot);
                let failure_finalize_snapshot =
                    crate::pipeline::stage_finalize::FailureFinalizeSnapshot {
                        request_id: audit_snapshot.request_id.clone(),
                        credential_id: audit_snapshot.credential_id.clone(),
                        project_id: audit_snapshot.project_id.clone(),
                        user_id: failure_user_id,
                        model: Some(resolved_model_for_cb.clone()),
                        provider: Some(failure_provider),
                        started_at: audit_snapshot.started_at,
                        pre_deducted_tokens: audit_snapshot.pre_deducted_tokens,
                        request_audit: audit_snapshot,
                    };
                let state_for_finalize = Arc::clone(&state_for_cb);
                let finalizer = state_for_finalize.track_audit_finalizer();
                let classified = classified.cloned();
                tokio::spawn(async move {
                    let _finalizer = finalizer;
                    let _timer =
                        crate::pipeline::perf::span(crate::pipeline::perf::Stage::Finalize);
                    use crate::pipeline::stage_finalize::StreamFailureCause;
                    if matches!(
                        cause,
                        StreamFailureCause::Upstream | StreamFailureCause::Deadline
                    ) && classified
                        .as_ref()
                        .is_none_or(|e| crate::model_availability::observation::relevant(e, true))
                    {
                        if let Some(obs) = availability {
                            obs.publish(&state_for_finalize).await;
                        }
                    }
                    crate::pipeline::stage_finalize::run_stream_failure(
                        failure_finalize_snapshot,
                        &state_for_finalize,
                        &failure_message,
                        cause,
                        classified.as_ref(),
                    )
                    .await;
                });
            }
            tracing::debug!(
                provider = %provider_id,
                chunks = metrics.chunk_count,
                bytes = metrics.total_bytes,
                duration_ms = metrics.total_duration_ms,
                success,
                "stream completed"
            );
        },
    );

    if let Some(terminal) = terminal {
        tracked = tracked.with_validated_owner_terminal(terminal);
    } else if ctx.canonical_req.endpoint_kind == EndpointKind::Responses {
        tracked = tracked.with_responses_terminal(tier);
    }
    tracked
}
