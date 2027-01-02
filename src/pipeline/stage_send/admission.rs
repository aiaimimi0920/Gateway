//! Recheck hard admission before reservation and again through the attempt gate before send.
use super::*;

pub(super) async fn acquire(
    ctx: &PipelineContext,
    state: &Arc<AppState>,
    candidate: &crate::routing::candidate::RouteCandidate,
    controller: &Arc<crate::concurrency::aimd::AimdController>,
) -> Result<crate::concurrency::aimd::ConcurrencyPermit, GatewayError> {
    let _timer = crate::pipeline::perf::span(crate::pipeline::perf::Stage::Permit);
    let account = recovery_wait::cancellable(
        ctx.caller_cancel.clone(),
        ctx.request_budget.clone(),
        state,
        state
            .lifecycle
            .account_concurrency
            .acquire(state, candidate),
    )
    .await??;
    let permit = recovery_wait::cancellable(
        ctx.caller_cancel.clone(),
        ctx.request_budget.clone(),
        state,
        controller.acquire(),
    )
    .await?;
    Ok(permit.with_optional_guard(account))
}

pub(super) fn record_rejection(
    ctx: &mut PipelineContext,
    candidate: &crate::routing::candidate::RouteCandidate,
    error: &GatewayError,
) {
    // Budget/cancellation errors may carry the previous sender's error code.
    // They stop this request, not prove a refusal by the current candidate.
    if error.request_budget_stop_reason().is_none() {
        crate::pipeline::stage_route::rejections::record_error(ctx, candidate, error);
    }
}

pub(super) fn record_unsent_next(
    ctx: &mut PipelineContext,
    candidate: &crate::routing::candidate::RouteCandidate,
    result: &Result<PipelineOutput, AttemptError>,
    before: (u32, Option<Option<u16>>),
) {
    if let Err(AttemptError::Next(error)) = result {
        if ctx.route_attempt_count() == before.0 {
            if crate::upstream::vercel_credit_guard::local_denial(error)
                || crate::upstream::cloudflare_neuron_guard::local_denial(error)
                || error.code.as_deref() == Some("unsupported_web_search")
            {
                ctx.unsent_fallback_origin
                    .get_or_insert_with(|| candidate.provider_account_id.clone());
            }
            // Preserve both the legacy default and any previous actual response.
            // Stop/success/sent outcomes retain their own observation.
            ctx.observed_upstream_status = before.1;
            record_rejection(ctx, candidate, error);
        }
    }
}

/// Authorization has already filtered this candidate; privacy must latch before any skip.
pub(super) fn preflight(
    ctx: &mut PipelineContext,
    candidate: &crate::routing::candidate::RouteCandidate,
) -> Result<(), GatewayError> {
    crate::protocol::commandcode::zdr::latch(&mut ctx.request_headers, &candidate.payload)?;
    crate::protocol::bedrock_turn::validate_request(
        crate::protocol::call_flow::prepare(&candidate.payload)?
            .payload
            .as_ref(),
        &ctx.canonical_req,
    )
}

pub(super) fn validate_plan(
    ctx: &mut PipelineContext,
    candidate: &crate::routing::candidate::RouteCandidate,
    candidate_index: usize,
    payload: &crate::routing::candidate::ProviderAccountPayload,
    model: &str,
) -> Result<(), GatewayError> {
    if ctx
        .native_wire
        .as_ref()
        .is_some_and(|wire| wire.websocket.is_some())
    {
        let scope = websocket_scope(ctx, candidate, candidate_index, payload, model)?;
        let socket = ctx
            .native_wire
            .as_mut()
            .and_then(|wire| Arc::make_mut(wire).websocket.as_mut())
            .ok_or_else(|| GatewayError::server_error("Missing native WebSocket"))?;
        // Cash admission requires full history and rejects explicit parents.
        // Do not introduce a parent after that check through the automatic path.
        let allow_automatic = ctx.cash_charge.is_none()
            && ctx.admitted_access_balance_mode.as_deref() != Some("cash_prepaid");
        socket.authorize(scope, &ctx.canonical_req.raw_body, allow_automatic)?;
    }
    // SenseNova's native planner owns media and reasoning-history validation.
    // Reject before begin_attempt so local input errors neither claim a send nor
    // poison credential health. Reuse that planner instead of duplicating its rules.
    if crate::protocol::sensenova::owns_payload(payload)
        || crate::protocol::opencode::owns_payload(payload)
        || ctx
            .canonical_req
            .raw_body
            .get(crate::protocol::bedrock_turn::HISTORY_FIELD)
            .is_some()
    {
        crate::upstream::client::UpstreamClient::build_request_plan(
            payload,
            &ctx.canonical_req,
            model,
            ctx.canonical_req.stream,
        )
        .map_err(|error| {
            crate::pipeline::stage_route::rejections::record_error(ctx, candidate, &error);
            error
        })?;
    }
    Ok(())
}

// Only this digest crosses into the socket. Neither caller hints nor a model
// alias are a substitute for the authenticated principal and actual route.
fn websocket_scope(
    ctx: &PipelineContext,
    candidate: &crate::routing::candidate::RouteCandidate,
    candidate_index: usize,
    payload: &crate::routing::candidate::ProviderAccountPayload,
    model: &str,
) -> Result<[u8; 32], GatewayError> {
    use sha2::{Digest, Sha256};
    let s = ctx
        .session
        .as_ref()
        .ok_or_else(|| GatewayError::unauthorized("WebSocket session required"))?;
    let projected = ctx
        .projected_access_candidates
        .get(candidate_index)
        .map(|r| {
            (
                &r.requesting_access_key_id,
                &r.source_access_key_id,
                &r.platform_access_id,
            )
        });
    let body = &ctx.canonical_req.raw_body;
    let scope = (
        (
            super::super::cpa_scope::caller_scope(ctx),
            &s.tenant_id,
            &s.project_id,
            &s.user_id,
            &s.credential_ref,
            &s.scopes,
            &s.api_key_id,
            &s.user_credential_id,
            &s.access_key_id,
            &s.access_key_kind,
        ),
        (
            &ctx.neuro_user_id,
            &ctx.account_group_id,
            &ctx.credential_ref,
            &ctx.requesting_access_key_id,
            &ctx.source_access_key_id,
            projected,
            &ctx.access_projection_version,
            &ctx.route_policy_id,
            &ctx.admitted_access_balance_mode,
        ),
        (
            &candidate.provider_account_id,
            &candidate.provider_credential_id,
            &payload.credential_id,
            &payload.adapter,
            &ctx.pre_mapped_from_model,
            &ctx.canonical_req.requested_model,
            model,
        ),
        (
            &body["user"],
            &body["safety_identifier"],
            &body["prompt_cache_key"],
            &body["session_id"],
            &body["thread_id"],
            &body["conversation"],
        ),
    );
    let mut digest = Sha256::new();
    serde_json::to_writer(&mut digest, &scope)
        .map_err(|_| GatewayError::server_error("Cannot bind WebSocket session"))?;
    Ok(digest.finalize().into())
}

pub(super) async fn prepare(
    state: &Arc<AppState>,
    candidate: &crate::routing::candidate::RouteCandidate,
    request: &crate::protocol::canonical::CanonicalRelayRequest,
) -> Result<(String, stage_rate_limit::eligibility::EligibilityCheck), GatewayError> {
    crate::routing::call_flow::validate_prepared_candidate(candidate)?;
    let model = upstream_model_helpers::candidate_model(candidate, request).to_string();
    let eligibility =
        stage_rate_limit::eligibility::EligibilityCheck::new(state, candidate, &model);
    eligibility.check().await?;
    Ok((model, eligibility))
}

pub(super) async fn record_running(
    ctx: &PipelineContext,
    state: &AppState,
    candidate: &crate::routing::candidate::RouteCandidate,
    payload: &crate::routing::candidate::ProviderAccountPayload,
    model: &str,
) {
    crate::debug_audit::candidate(candidate, model);
    let _timer = crate::pipeline::perf::span(crate::pipeline::perf::Stage::Audit);
    // OAuth and quota preparation may still reject. Publish the exact identity
    // through actual-attempt finalization, not a persistent zero-send attribution.
    if crate::protocol::sap_aicore::owns_payload(payload)
        || stage_rate_limit::quota_send::guarded(payload)
    {
        return;
    }
    if let (Some(local), Some(audit_id)) = (&state.local_runtime, &ctx.request_audit_id) {
        if let Err(error) = local
            .route_audit(audit_id, &candidate.provider_account_id, model)
            .await
        {
            warn!(code = ?error.code, "Failed to attribute local running request");
        }
    }
}
