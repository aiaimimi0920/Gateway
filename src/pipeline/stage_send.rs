// ---------------------------------------------------------------------------
// Pipeline stage 4 — upstream dispatch with retry and provider fallback
//
// Iterates the candidate queue, acquires a concurrency permit per candidate,
// then either:
//   - non-streaming: calls execute_with_retry → returns PipelineOutput::Json
//   - streaming:     calls execute_stream     → wraps in TrackedStream
//                                               → returns PipelineOutput::Sse
//
// If a candidate fails, the next one in the queue is tried.  The outer loop
// provides provider-level fallback; the inner retry loop (execute_with_retry)
// handles per-provider transient failures.
// ---------------------------------------------------------------------------

mod tool_stream;

use std::{sync::Arc, time::Instant};

use bytes::Bytes;
use futures::StreamExt;
use tracing::{debug, warn};

use crate::concurrency::aimd::FailureKind;
use crate::db;
use crate::error::{classify_upstream_error, FallbackHint, GatewayError};
use crate::keepalive;
use crate::metrics::attempt::ProviderAttemptCancellation;
use crate::metrics::diagnostics::ReliabilityEvent;
use crate::metrics::request::{global_gateway_metrics, GatewayMetrics, ProviderMetricOutcome};
use crate::protocol::accio;
use crate::protocol::anthropic;
use crate::protocol::canonical::{EndpointKind, MessageRole, ProtocolFamily};
use crate::protocol::chatgpt::web_reverse as chatgpt_web;
use crate::protocol::freebuff;
use crate::protocol::grok;
use crate::protocol::kiro;
use crate::protocol::openai;
use crate::protocol::registry::{
    CHATAIBOT_IMAGES_FAMILY, GEMINI_BUSINESS_IMAGES_FAMILY, GEMINI_CANVAS_IMAGES_FAMILY,
    GEMINI_CANVAS_MUSIC_FAMILY, GEMINI_CANVAS_VIDEOS_FAMILY, GEMINI_GENERATE_CONTENT_FAMILY,
    LUMALABS_AUDIO_FAMILY, LUMALABS_IMAGES_FAMILY, LUMALABS_VIDEOS_FAMILY,
    OPENAI_AUDIO_SPEECH_FAMILY, OPENAI_AUDIO_TRANSCRIPTIONS_FAMILY, OPENAI_EMBEDDINGS_FAMILY,
    OPENAI_IMAGES_EDITS_FAMILY, OPENAI_IMAGES_GENERATIONS_FAMILY, OPENAI_MUSIC_GENERATIONS_FAMILY,
    OPENAI_VIDEOS_GENERATIONS_FAMILY, PRODUCER_IMAGES_FAMILY, PRODUCER_MUSIC_FAMILY,
    PRODUCER_VIDEOS_FAMILY, SUNO_IMAGES_FAMILY, SUNO_MUSIC_FAMILY, SUNO_VIDEOS_FAMILY,
    UDIO_IMAGES_FAMILY, UDIO_MUSIC_FAMILY, UDIO_VIDEOS_FAMILY,
};
use crate::protocol::responses;
use crate::protocol::stream_error::StreamError;
use crate::protocol::tool_choice::{self, CanonicalToolChoice};
use crate::protocol::tool_inject;
use crate::provider_failure::classify_provider_failure;
use crate::provider_runtime;
use crate::rate_limit::ProviderRateLimitRejections;
use crate::retry::{RetryAttemptObservation, RetryPolicy};
use crate::state::AppState;
use crate::upstream::response_types::UpstreamStreamingResponse;
use crate::upstream::stream::{
    snapshot_tapped_archive, snapshot_tapped_completion_semantics, snapshot_tapped_usage,
    tap_sse_completion_semantics_with_error, tap_sse_usage_with_error,
    tap_stream_archive_with_error, TrackedStream,
};
use crate::upstream::upstream_model_helpers;

use super::{BinaryPipelineResponse, PipelineContext, PipelineOutput};
use tool_stream::{tool_detection_placement, wrap_injected_openai_stream};

use super::stage_rate_limit;
use attempt::{AttemptError, ByteStream, PreparedAttempt, UsageHandle};
mod admission;
mod attempt;
mod buffered;
mod chatgpt_policy;
mod chatgpt_recovery;
mod chatgpt_stream_recovery;
#[cfg(all(test, feature = "copilot-sdk-runtime"))]
mod copilot_tests;
mod cursor_remote_dispatch;
mod endpoint_policy;
mod feedback;
mod freebuff_catalog;
mod model_fallback;
mod model_health;
mod model_observation;
mod native_json_observation;
mod pack;
mod qwen_recovery;
mod recovery_wait;
mod responses_bridge;
mod responses_bridge_stream;
mod responses_wire;
mod selection;
mod stream_preflight;
mod stream_translation;
mod streaming;
mod tool_bridge;
use chatgpt_policy::{
    chatgpt_web_browser_fallback_forbidden_error, chatgpt_web_request_time_browser_allowed,
    chatgpt_web_request_time_browser_path_needed, should_escalate_chatgpt_web_to_browser_relay,
    should_refresh_chatgpt_web_after_failure,
};
use chatgpt_recovery::execute_chatgpt_web_nonstream_with_recovery;
use chatgpt_stream_recovery::execute_chatgpt_web_stream_with_recovery;
use endpoint_policy::{
    expects_binary_passthrough, expects_json_passthrough, is_conversation_endpoint,
    observe_provider_rate_limit_rejection,
};
use feedback::{
    classify_failure_kind, observe_fallback_metric, observe_provider_attempt_metric,
    observe_provider_failure_metric, observe_provider_result_metric,
    observe_provider_stream_metric, observe_provider_success_metric, retry_policy_for_request,
    should_record_provider_failure, should_try_next_candidate, spawn_record_provider_failure,
    spawn_record_provider_success,
};
use pack::{caller_visible_reply_model, pack_response};
use qwen_recovery::{
    execute_qwen_web_nonstream_with_recovery, execute_qwen_web_stream_with_recovery,
};
use selection::{infer_canonical_completion_semantics, set_selected_candidate};
use tool_bridge::{
    maybe_apply_xml_tool_response_bridge, prepare_candidate_tools_and_cache,
    use_text_only_tool_bridge,
};

/// Execute the upstream call with provider fallback.
///
/// Iterates the candidate queue built by [`stage_route`].  For each candidate:
/// 1. Acquires an AIMD concurrency permit.
/// 2. Dispatches the request (streaming or not).
/// 3. On success, feeds back to the AIMD controller and returns.
/// 4. On failure, determines whether to try the next candidate or abort.
pub async fn run(
    ctx: &mut PipelineContext,
    state: &Arc<AppState>,
) -> Result<PipelineOutput, GatewayError> {
    crate::routing::config::cursor::local_auto::reject(&ctx.canonical_req)?;
    if let Some(result) = cursor_remote_dispatch::try_send(ctx, state).await {
        return result;
    }
    crate::routing::config::cursor::reject_unavailable_model(
        ctx.canonical_req.requested_model.as_deref(),
    )?;
    recovery_wait::run(ctx, state).await
}

async fn run_candidates(
    ctx: &mut PipelineContext,
    state: &Arc<AppState>,
    waiting: &mut Option<recovery_wait::WaitingCandidate>,
) -> Result<PipelineOutput, GatewayError> {
    endpoint_policy::validate_streaming(&ctx.canonical_req)?;

    if ctx.candidates.is_empty() {
        return Err(GatewayError::server_error(
            "no provider candidates available for this request",
        ));
    }

    let mut last_error: Option<GatewayError> = None;
    let mut hop_budget = model_fallback::HopBudget::default();
    let mut rejected_fallback = false;
    let mut rejected_by_policy = false;
    let mut provider_rate_limit_rejections = ProviderRateLimitRejections::default();
    let mut cached_messages_text: Option<String> = None;

    // Clone candidates so we can iterate without holding a mutable ref.
    let candidates = ctx.candidates.clone();

    for (candidate_index, candidate) in candidates.iter().enumerate() {
        ctx.request_budget.check_inflight()?;
        if !ctx.provider_allowed_for_send(&candidate.provider_account_id) {
            rejected_by_policy = true;
            continue;
        }
        if ctx.crosses_fallback_boundary(&candidate.provider_account_id)
            && !ctx.provider_explicitly_allowed_for_send(&candidate.provider_account_id)
            && !ctx.fallback_provider_authorized_in_hop(
                &candidate.provider_account_id,
                candidate.model_fallback_hop,
            )
        {
            rejected_fallback = true;
            continue;
        }
        if !hop_budget.enter(ctx, &candidates, candidate_index)? {
            continue;
        }
        admission::preflight(ctx, candidate)?;
        let (model, eligibility) =
            match admission::prepare(state, candidate, &ctx.canonical_req).await {
                Ok(prepared) => prepared,
                Err(error)
                    if crate::request_wait::recoverable(&error)
                        || matches!(
                            error.code.as_deref(),
                            Some(
                                "upstream_credential_unavailable"
                                    | "upstream_balance_unavailable"
                                    | "oauth_reauthorization_required"
                                    | "site_health_route_restricted"
                                    | "model_circuit_open"
                            )
                        ) =>
                {
                    super::stage_route::rejections::record_error(ctx, candidate, &error);
                    recovery_wait::remember(
                        waiting,
                        candidate_index,
                        &error,
                        false,
                        &ctx.request_budget,
                    );
                    last_error = Some(error);
                    continue;
                }
                Err(error) => {
                    super::stage_route::rejections::record_error(ctx, candidate, &error);
                    return Err(error);
                }
            };
        let route_policy_config = ctx.route_policy_config.clone();
        let provider_attempt_gate = super::stage_rate_limit::provider_attempt_gate(
            ctx,
            state,
            &candidate.provider_account_id,
        )?
        .with_audit_candidate(candidate, &model)
        .with_eligibility(eligibility)
        .with_circuit(crate::routing::admission::attempt(state, candidate, &model));
        if ctx
            .session
            .as_ref()
            .and_then(|session| session.access_key_kind.as_deref())
            == Some("auto_route")
        {
            if let Some(projected_row) = ctx.projected_access_candidates.get(candidate_index) {
                if ctx.quota_credential_id.as_deref()
                    != Some(projected_row.source_access_key_id.as_str())
                {
                    if let (Some(previous_access_key_id), Some(pg_pool)) =
                        (ctx.quota_credential_id.as_deref(), state.pg_pool.as_ref())
                    {
                        db::refund_access_key_balance(
                            pg_pool,
                            &state.redis_pool,
                            previous_access_key_id,
                            ctx.quota_pre_deducted_tokens,
                        )
                        .await?;
                        ctx.quota_credential_id = None;
                        ctx.quota_pre_deducted_tokens = 0;
                    }
                    if let Some(pg_pool) = state.pg_pool.as_ref() {
                        let estimated = crate::redis::usage_tracking::estimate_token_count(
                            cached_messages_text
                                .get_or_insert_with(|| ctx.canonical_req.messages_text()),
                        )
                        .max(1);
                        let decision = db::pre_deduct_access_key_balance(
                            pg_pool,
                            &state.redis_pool,
                            &projected_row.source_access_key_id,
                            estimated,
                        )
                        .await?;
                        if decision.balance_mode.as_deref() == Some("cash_prepaid") {
                            return Err(GatewayError::bad_request("Cash-limited source keys cannot be dispatched through an aggregate key")
                                .with_code("cash_aggregate_unsupported"));
                        }
                        if !decision.allowed {
                            last_error = Some(
                                GatewayError::quota_exceeded("当前自动路由 key 的候选额度不足")
                                    .with_code(
                                        decision
                                            .reason
                                            .unwrap_or_else(|| "balance_not_allowed".to_string()),
                                    ),
                            );
                            continue;
                        }
                        ctx.quota_credential_id = Some(projected_row.source_access_key_id.clone());
                        ctx.quota_pre_deducted_tokens = decision.pre_deduct_amount;
                    }
                }
            }
        }
        debug!(
            req_id = %ctx.req_id,
            provider = %candidate.provider_account_id,
            label = %candidate.label,
            "trying candidate"
        );

        let reply_model = caller_visible_reply_model(&ctx.canonical_req, &model);
        let remote_browser_executor_configured = state
            .upstream_client
            .browser_executor_runtime_health()
            .remote_base_url
            .is_some();
        let browser_session_owns_auth = remote_browser_executor_configured
            && matches!(
                candidate.resolved_execution_mode,
                crate::routing::candidate::ProviderExecutionMode::BrowserBacked
            )
            && matches!(
                candidate.adapter.as_str(),
                "suno_compatible" | "udio_compatible"
            );
        let mut effective_payload = if browser_session_owns_auth {
            candidate.payload.clone()
        } else {
            match keepalive::ensure_payload_ready(
                &state.redis_pool,
                state.pg_pool.as_ref(),
                state.upstream_client.client(),
                &candidate.payload,
                ctx.session
                    .as_ref()
                    .map(|session| session.project_id.as_str()),
                ctx.canonical_req.explicit_session_key.as_deref(),
                ctx.canonical_req.previous_response_id.as_deref(),
                &candidate.provider_account_id,
                &model,
            )
            .await
            {
                Ok(payload) => payload,
                Err(e) => {
                    if should_try_next_candidate(&e) {
                        warn!(
                            req_id = %ctx.req_id,
                            provider = %candidate.provider_account_id,
                            error = %e,
                            "credential keepalive preflight failed; trying next"
                        );
                        last_error = Some(e);
                        continue;
                    } else {
                        return Err(e);
                    }
                }
            }
        };

        // Keepalive/session refresh may rewrite runtime auth material, but it
        // must not silently change which adapter/protocol send path is used.
        effective_payload.adapter = candidate.adapter.clone();
        crate::protocol::commandcode::zdr::apply(&mut ctx.request_headers, &mut effective_payload)?;
        let retry_policy = retry_policy_for_request(&ctx.canonical_req, &effective_payload);

        // ── XML tool injection for models without native tool support ────
        let text_only_tool_bridge =
            use_text_only_tool_bridge(&ctx.canonical_req, &effective_payload, &model);
        let has_tool_history = ctx
            .canonical_req
            .messages
            .iter()
            .any(|message| !message.tool_calls.is_empty() || message.role == MessageRole::Tool);
        let tools_were_injected = !ctx.canonical_req.tools.is_empty() && text_only_tool_bridge;
        if crate::protocol::responses::has_desktop_tool_envelope(&ctx.canonical_req) {
            if text_only_tool_bridge && (tools_were_injected || has_tool_history) {
                return Err(super::stage_route::dots::native_tools_required());
            }
            super::stage_route::dots::validate_native_tools(
                &effective_payload,
                &ctx.canonical_req,
                &model,
            )?;
        }
        // Streaming native-tool paths never activate XML tool detection (`detect_tools == false`),
        // so elide deep-cloning 50-120 KB of tool JSON Schemas on every streaming candidate.
        let (original_tools, original_tool_choice) =
            if !ctx.canonical_req.stream || tools_were_injected {
                (
                    ctx.canonical_req.tools.clone(),
                    ctx.canonical_req.tool_choice.clone(),
                )
            } else {
                (Vec::new(), None)
            };

        // Compact has no generation/tool-bridge equivalent. Reject incompatible
        // candidates before admission rather than accidentally creating a response.
        if ctx
            .native_wire
            .as_ref()
            .is_some_and(|wire| wire.compact || wire.websocket.is_some())
            && (!crate::upstream::client::UpstreamClient::uses_native_codex(
                &effective_payload,
                &ctx.canonical_req,
                &model,
            ) || (text_only_tool_bridge && (tools_were_injected || has_tool_history)))
        {
            return Err(GatewayError::bad_request(
                "Compact/WebSocket requires a native Codex Responses route without tool conversion",
            ));
        }

        // A caller's invalid continuation is not an attempted provider failure.
        admission::validate_plan(ctx, candidate, &effective_payload, &model)?;
        admission::record_running(ctx, state, candidate, &effective_payload, &model).await;
        if candidate.adapter == "freebuff_compatible" {
            if let Some(target) =
                freebuff::business_target::read(effective_payload.extra_body.as_ref())?
            {
                return Box::pin(freebuff_catalog::send(
                    ctx,
                    state,
                    candidate,
                    candidate_index,
                    &model,
                    target,
                    provider_attempt_gate,
                ))
                .await;
            }
        }

        // Acquire concurrency before admission so a queued/cancelled request does
        // not consume a provider-attempt slot before it can be sent.
        let controller = state
            .concurrency_registry
            .get_or_create(&candidate.provider_account_id);
        let permit = admission::acquire(ctx, state, candidate, &controller).await?;
        if let Err(error) = provider_attempt_gate.admit().await {
            drop(permit);
            admission::record_rejection(ctx, candidate, &error);
            recovery_wait::remember(waiting, candidate_index, &error, false, &ctx.request_budget);
            if crate::request_wait::recoverable(&error) {
                last_error = Some(error);
                continue;
            }
            if matches!(
                error.code.as_deref(),
                Some(
                    "upstream_credential_unavailable"
                        | "upstream_balance_unavailable"
                        | "oauth_reauthorization_required"
                )
            ) {
                last_error = Some(error);
                continue;
            }
            if observe_provider_rate_limit_rejection(&mut provider_rate_limit_rejections, &error) {
                warn!(
                    req_id = %ctx.req_id,
                    provider = %candidate.provider_account_id,
                    "provider attempt rejected by route-policy rate limit"
                );
                continue;
            }
            return Err(error);
        }

        let (original_messages_text, cached_anthropic_pack) = prepare_candidate_tools_and_cache(
            ctx,
            &candidate.adapter,
            &model,
            text_only_tool_bridge,
            has_tool_history,
            tools_were_injected,
            &mut cached_messages_text,
        );

        let model_for_feedback = model.clone();
        let latency_key =
            crate::routing::latency::LatencyKey::for_request(candidate, &ctx.canonical_req);
        let terminal_gate = provider_attempt_gate.clone();
        let attempt = PreparedAttempt {
            route_policy_config,
            provider_attempt_gate,
            model,
            reply_model,
            effective_payload,
            retry_policy,
            original_tools,
            original_tool_choice,
            original_messages_text,
            tools_were_injected,
            controller,
            permit,
        };
        if let Some(error) = last_error.as_ref() {
            observe_fallback_metric(global_gateway_metrics(), error);
        }
        let before = (ctx.route_attempt_count(), ctx.observed_upstream_status);
        let candidate_started_at = Instant::now();
        // Never cancel admission/reservation transactions: their result must first
        // reach ctx so failure settlement can refund the exact source reservation.
        let result = anthropic::request::with_cached_pack(
            cached_anthropic_pack,
            Box::pin(recovery_wait::send_cancellable(
                ctx,
                state,
                candidate,
                candidate_index,
                attempt,
            )),
        )
        .await;
        admission::record_unsent_next(ctx, candidate, &result, before);
        if let Err(AttemptError::Next(error) | AttemptError::Stop(error)) = &result {
            terminal_gate.finish_error(error);
            let sent = ctx.route_attempt_count() > before.0;
            recovery_wait::remember(waiting, candidate_index, error, sent, &ctx.request_budget);
            if sent {
                model_health::record_rate_limit(
                    ctx,
                    state,
                    candidate,
                    candidate_index,
                    &model_for_feedback,
                    error,
                )
                .await;
            }
        }
        match result {
            Ok(output) => {
                if !ctx.canonical_req.stream {
                    terminal_gate.finish_success();
                    if let Some(key) = latency_key {
                        state
                            .routing_latency
                            .record(key, candidate_started_at.elapsed());
                    }
                }
                return Ok(output);
            }
            Err(err) => {
                let sent = ctx.route_attempt_count() > before.0;
                let error = hop_budget.advance_or_abort_attempt(
                    ctx,
                    &candidates,
                    candidate_index,
                    sent,
                    err,
                )?;
                last_error = Some(error);
            }
        }
    }

    Err(model_fallback::resolve_exhausted_candidates_error(
        ctx,
        rejected_fallback,
        rejected_by_policy,
        provider_rate_limit_rejections,
        last_error,
    ))
}

#[cfg(test)]
mod tests;
