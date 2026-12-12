//! Authorize a pinned continuation or choose a route that preserves native desktop tools.
use crate::{
    error::GatewayError, pipeline::PipelineContext, routing::candidate::RouteCandidate,
    upstream::dots::ContinuationPin,
};
use crate::{
    protocol::{
        canonical::{CanonicalRelayRequest, EndpointKind},
        commandcode, dots, responses,
    },
    routing::candidate::ProviderAccountPayload,
    upstream::client::UpstreamClient,
};

pub(in crate::pipeline) fn native_tools_required() -> GatewayError {
    GatewayError::bad_request(
        "`additional_tools`, namespaced and custom tools require a route that preserves their Responses semantics.",
    )
    .with_code("responses_native_tools_required")
}

pub(in crate::pipeline) fn validate_native_tools(
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<(), GatewayError> {
    if payload.adapter == dots::ADAPTER {
        return dots::request::prepare(req, model).map(|_| ());
    }
    // Command Code owns its transport. Only the catalog-selected Responses
    // lane may join this check; its Chat bridge cannot carry custom tools.
    let commandcode_responses = req.endpoint_kind == EndpointKind::Responses
        && commandcode::native_json::selected(payload, req);
    if !commandcode_responses && !UpstreamClient::uses_native_codex(payload, req, model) {
        return Err(native_tools_required());
    }
    // The transport can be native yet its planner may still repack or remove
    // fields. Allow model mapping and only the wire-safe replay normalization.
    let plan = UpstreamClient::build_request_plan(payload, req, model, req.stream)?;
    let preserved = req.raw_body.as_object().is_some_and(|original| {
        plan.body.as_ref().is_some_and(|body| {
            original.iter().all(|(key, value)| {
                key == "model"
                    || body.get(key).is_some_and(|planned| {
                        if key == "input" {
                            responses::preserves_replayed_input(value, planned)
                        } else {
                            value == planned
                        }
                    })
            })
        })
    });
    if !preserved {
        return Err(native_tools_required());
    }
    Ok(())
}

pub(super) fn retain_native_tools<T>(
    ctx: &mut PipelineContext,
    candidates: Vec<RouteCandidate>,
    projected: Option<Vec<T>>,
    pin: Option<&ContinuationPin>,
) -> Result<(Vec<RouteCandidate>, Option<Vec<T>>), GatewayError> {
    if candidates.is_empty() && pin.is_none() {
        return Ok((candidates, projected));
    }
    let has_projection = projected.is_some();
    assert!(projected
        .as_ref()
        .is_none_or(|rows| rows.len() == candidates.len()));
    let mut projected = projected.into_iter().flatten();
    let mut kept = Vec::new();
    let mut kept_rows = Vec::new();
    let mut dots_error = None;
    for candidate in candidates {
        let row = projected.next();
        if pin.is_some_and(|pin| !matches(ctx, &candidate, pin)) {
            continue;
        }
        let model = crate::upstream::upstream_model_helpers::candidate_model(
            &candidate,
            &ctx.canonical_req,
        );
        match validate_native_tools(&candidate.payload, &ctx.canonical_req, model) {
            Ok(()) => {
                kept.push(candidate);
                kept_rows.extend(row);
            }
            Err(error) => {
                super::rejections::record_error(ctx, &candidate, &error);
                if candidate.payload.adapter == dots::ADAPTER && dots_error.is_none() {
                    dots_error = Some(error);
                }
            }
        }
    }
    if kept.is_empty() {
        return Err(dots_error.unwrap_or_else(|| {
            if pin.is_some() {
                unavailable()
            } else {
                native_tools_required()
            }
        }));
    }
    Ok((kept, has_projection.then_some(kept_rows)))
}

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
