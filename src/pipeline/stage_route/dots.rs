//! Continuations narrow the already authorized route before reservation.
use crate::{
    error::GatewayError, pipeline::PipelineContext, routing::candidate::RouteCandidate,
    upstream::dots::ContinuationPin,
};

pub(super) fn unavailable() -> GatewayError {
    let mut error = crate::protocol::dots::stop(
        GatewayError::bad_request(
            "Dots continuation has no matching authorized account, credential and model.",
        )
        .with_code("dots_continuation_route_unavailable"),
    );
    error.http_status = Some(409);
    error
}

fn matches(ctx: &PipelineContext, candidate: &RouteCandidate, pin: &ContinuationPin) -> bool {
    candidate.adapter == crate::protocol::dots::ADAPTER
        && ctx.provider_allowed_for_send(&candidate.provider_account_id)
        && candidate.provider_account_id == pin.provider_account_id
        && candidate.payload.credential_id == pin.credential_id
        && crate::upstream::upstream_model_helpers::candidate_model(candidate, &ctx.canonical_req)
            == pin.model
}

pub(super) fn retain(
    ctx: &PipelineContext,
    candidates: &mut Vec<RouteCandidate>,
    pin: &ContinuationPin,
) -> Result<(), GatewayError> {
    candidates.retain(|candidate| matches(ctx, candidate, pin));
    if candidates.is_empty() {
        Err(unavailable())
    } else {
        Ok(())
    }
}

pub(super) fn retain_projected(
    ctx: &mut PipelineContext,
    pin: &ContinuationPin,
) -> Result<(), GatewayError> {
    assert_eq!(
        ctx.candidates.len(),
        ctx.projected_access_candidates.len(),
        "authorized Dots route rows must remain aligned"
    );
    let indexes = ctx
        .candidates
        .iter()
        .enumerate()
        .filter_map(|(index, candidate)| matches(ctx, candidate, pin).then_some(index))
        .collect::<Vec<_>>();
    if indexes.is_empty() {
        return Err(unavailable());
    }
    // Both vectors originate from the same authorized access rows.
    ctx.projected_access_candidates = indexes
        .iter()
        .map(|&i| ctx.projected_access_candidates[i].clone())
        .collect();
    ctx.candidates = indexes.iter().map(|&i| ctx.candidates[i].clone()).collect();
    Ok(())
}
