//! Keep authorized rows aligned when filtering native tools and compaction windows.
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

pub(in crate::pipeline) fn mode_required() -> GatewayError {
    GatewayError::bad_request(
        "No authorized native Responses route can preserve the requested mode.",
    )
    .with_code("responses_native_mode_required")
}

// Ordinary fixed efforts do not change replay policy or require a second request plan.
// Narrow a mixed local pool only when the caller actually has a declared native row.
pub(super) fn retain_astra_effort(
    ctx: &PipelineContext,
    candidates: &mut Vec<RouteCandidate>,
) -> Result<(), GatewayError> {
    use crate::protocol::chatgpt::codex_client::catalog::capabilities::Effort;
    use serde::Deserialize;
    let req = &ctx.canonical_req;
    let Some(model) = req.requested_model.as_deref() else {
        return Ok(());
    };
    if req.endpoint_kind != EndpointKind::Responses {
        return Ok(());
    }
    let value = &req.raw_body["reasoning"]["effort"];
    if !value.is_string() || value == "disabled" || value == "persistent" {
        return Ok(());
    }
    let Some(snapshot) = &ctx.cash_route_snapshot else {
        return Ok(());
    };
    let declaration = |c: &RouteCandidate| {
        if c.model_fallback_hop != 0
            || crate::upstream::upstream_model_helpers::candidate_model(c, req) != model
        {
            return None;
        }
        if let Some((caps, _)) = ctx.hosted_astra.lookup(model, c, &c.payload) {
            return caps;
        }
        snapshot
            .indexed_codex_declaration(&c.provider_account_id, &c.payload, model)
            .map(|(_, caps)| caps)
    };
    if candidates
        .iter()
        .any(|c| declaration(c).is_some_and(|caps| caps.efforts.is_some()))
    {
        let effort = Effort::deserialize(value).ok();
        candidates.retain(|c| {
            declaration(c).is_some_and(|caps| {
                caps.efforts
                    .as_ref()
                    .is_some_and(|v| effort.is_some_and(|e| v.contains(&e)))
                    && UpstreamClient::codex_responses_transport(&c.payload, model, Some(model))
            })
        });
        if candidates.is_empty() {
            return Err(GatewayError::bad_request(
                "No authorized native route supports the requested reasoning.effort.",
            )
            .with_code("unsupported_reasoning_effort"));
        }
    }
    Ok(())
}

pub(in crate::pipeline) fn validate_send(
    ctx: &PipelineContext,
    candidate: &RouteCandidate,
    payload: &ProviderAccountPayload,
    model: &str,
    converts_tools: bool,
) -> Result<(), GatewayError> {
    if let Some(modes) = ctx.request_budget.native_modes() {
        validate_mode(ctx, candidate, payload, model, modes, native_window(ctx))
    } else if native_window(ctx) {
        validate_window(ctx, payload, model)
    } else if responses::has_desktop_tool_envelope(&ctx.canonical_req) {
        if converts_tools {
            return Err(native_tools_required());
        }
        validate_native_tools(payload, &ctx.canonical_req, model)
    } else {
        Ok(())
    }
}

fn validate_mode(
    ctx: &PipelineContext,
    candidate: &RouteCandidate,
    payload: &ProviderAccountPayload,
    model: &str,
    modes: responses::NativeModes,
    window: bool,
) -> Result<(), GatewayError> {
    use crate::protocol::chatgpt::codex_client::catalog::capabilities::{Effort, ASTRA};
    let req = &ctx.canonical_req;
    if modes.ultrafast && (model == ASTRA || req.requested_model.as_deref() == Some(ASTRA)) {
        return Err(GatewayError::bad_request(
            "Unsupported service_tier=ultrafast. For Fast use service_tier=fast or priority.",
        )
        .with_code("responses_native_mode_required"));
    }
    // Dots already has its own non-Astra `fast` wire format, not an alias
    // for Codex priority. Never send a native continuation through that adapter.
    if payload.adapter == dots::ADAPTER
        && (req.raw_body["service_tier"] == "fast" || modes.ultrafast)
        && req.requested_model.as_deref() != Some(ASTRA)
        && model != ASTRA
        && modes.persistent.is_none()
        && !window
        && candidate.model_fallback_hop == 0
    {
        return dots::request::prepare(req, model).map(|_| ());
    }
    let snapshot = ctx.cash_route_snapshot.as_ref().ok_or_else(mode_required)?;
    if req.requested_model.as_deref() != Some(model) {
        return Err(mode_required());
    }
    let hosted = ctx.hosted_astra.lookup(model, candidate, payload);
    let declaration = match hosted {
        Some((caps, _)) => caps,
        None => snapshot.codex_mode_declaration(&candidate.provider_account_id, payload, model),
    };
    let supported = match declaration {
        Some(caps) => {
            (!modes.priority || caps.fast == Some(true))
                && (!modes.ultrafast || caps.ultrafast == Some(true))
                && (modes.persistent.is_none()
                    || caps
                        .efforts
                        .as_ref()
                        .is_some_and(|e| e.contains(&Effort::Persistent)))
        }
        None => {
            modes.desktop_only
                && model == ASTRA
                && req.requested_model.as_deref() == Some(ASTRA)
                && hosted.is_none_or(|(_, desktop)| desktop)
                && snapshot.allows_desktop_loop(candidate, payload)
        }
    };
    if candidate.model_fallback_hop != 0
        || !supported
        || !UpstreamClient::codex_responses_transport(
            payload,
            model,
            req.requested_model.as_deref(),
        )
        || crate::pipeline::stage_send::use_text_only_tool_bridge(req, payload, model)
    {
        return Err(mode_required());
    }
    let compact = ctx.native_wire.as_ref().is_some_and(|w| w.compact);
    let accumulating =
        !compact && !req.stream && payload.prefers_forced_streaming_responses(req.endpoint_kind);
    let plan = if window {
        UpstreamClient::plan_native_window(payload, req, model, compact)?
    } else {
        UpstreamClient::build_request_plan(payload, req, model, req.stream || accumulating)?
    };
    if plan.response_kind != EndpointKind::Responses
        || !plan
            .body
            .as_ref()
            .is_some_and(|body| body["model"] == model)
    {
        return Err(mode_required());
    }
    check_preserved(req, &plan, accumulating).map_err(|_| mode_required())
}

pub(in crate::pipeline) fn native_tools_required() -> GatewayError {
    GatewayError::bad_request(
        "`additional_tools`, namespaced and custom tools require a route that preserves their Responses semantics.",
    )
    .with_code("responses_native_tools_required")
}

pub(in crate::pipeline) fn native_window(ctx: &PipelineContext) -> bool {
    ctx.native_wire.as_ref().is_some_and(|wire| wire.compact)
        || responses::has_compaction_input(&ctx.canonical_req)
}

pub(in crate::pipeline) fn validate_window(
    ctx: &PipelineContext,
    payload: &ProviderAccountPayload,
    model: &str,
) -> Result<(), GatewayError> {
    let req = &ctx.canonical_req;
    let compact = ctx.native_wire.as_ref().is_some_and(|wire| wire.compact);
    if crate::pipeline::stage_send::use_text_only_tool_bridge(req, payload, model)
        && (!req.tools.is_empty()
            || req.messages.iter().any(|m| {
                !m.tool_calls.is_empty() || m.role == crate::protocol::canonical::MessageRole::Tool
            }))
    {
        return Err(native_tools_required());
    }
    let plan = UpstreamClient::plan_native_window(payload, req, model, compact)?;
    if responses::has_desktop_tool_envelope(req) {
        let accumulating = !compact
            && !req.stream
            && payload.prefers_forced_streaming_responses(req.endpoint_kind);
        check_preserved(req, &plan, accumulating)?;
    }
    Ok(())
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
    if !commandcode_responses
        && !(req.endpoint_kind == EndpointKind::Responses
            && UpstreamClient::codex_responses_transport(
                payload,
                model,
                req.requested_model.as_deref(),
            ))
    {
        return Err(native_tools_required());
    }
    // The transport can be native yet its planner may still repack or remove
    // fields. Allow model mapping and only the wire-safe replay normalization.
    let accumulating = !commandcode_responses
        && !req.stream
        && payload.prefers_forced_streaming_responses(req.endpoint_kind);
    let plan = UpstreamClient::build_request_plan(payload, req, model, req.stream || accumulating)?;
    check_preserved(req, &plan, accumulating)
}

fn check_preserved(
    req: &CanonicalRelayRequest,
    plan: &crate::upstream::common::RequestPlan,
    accumulating: bool,
) -> Result<(), GatewayError> {
    let preserved = req.raw_body.as_object().is_some_and(|original| {
        plan.body.as_ref().is_some_and(|body| {
            original.iter().all(|(key, value)| {
                key == "model"
                    || body.get(key).is_some_and(|planned| {
                        if key == "input" {
                            responses::preserves_replayed_input(value, planned)
                        } else if key == "service_tier"
                            && responses::NativeModes::codex_fast_alias(req, &plan.url)
                        {
                            planned == "priority"
                        } else if accumulating && key == "stream" {
                            value == false && planned == true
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
    // Long Responses histories are shared by all candidates in this pass. Recheck
    // at send time, not once per credential in this immutable candidate scan.
    let window = native_window(ctx);
    let modes = ctx.request_budget.native_modes();
    let mut rejection = None;
    for candidate in candidates {
        let row = projected.next();
        if pin.is_some_and(|pin| !matches(ctx, &candidate, pin)) {
            continue;
        }
        let model = crate::upstream::upstream_model_helpers::candidate_model(
            &candidate,
            &ctx.canonical_req,
        );
        let result = if let Some(modes) = modes {
            validate_mode(ctx, &candidate, &candidate.payload, model, modes, window)
        } else if window {
            validate_window(ctx, &candidate.payload, model)
        } else {
            validate_native_tools(&candidate.payload, &ctx.canonical_req, model)
        };
        match result {
            Ok(()) => {
                kept.push(candidate);
                kept_rows.extend(row);
            }
            Err(error) => {
                super::rejections::record_error(ctx, &candidate, &error);
                if (modes.is_some() || window || candidate.payload.adapter == dots::ADAPTER)
                    && rejection.is_none()
                {
                    rejection = Some(error);
                }
            }
        }
    }
    if kept.is_empty() {
        return Err(rejection.unwrap_or_else(|| {
            if pin.is_some() {
                unavailable()
            } else {
                native_tools_required()
            }
        }));
    }
    Ok((kept, has_projection.then_some(kept_rows)))
}

#[cfg(all(test, feature = "line-chatgpt-codex-oauth-official"))]
mod mode_tests;

#[cfg(all(test, feature = "line-chatgpt-codex-oauth-official"))]
#[test]
fn compact_keeps_only_the_authorized_native_projection_before_attempt() {
    use crate::routing::config::RouteConfigStore;
    use serde_json::json;
    let store = RouteConfigStore::from_document(
        serde_json::from_value(json!({
            "providers":[
                {"id":"generic","adapter":"openai_compatible","base_url":"https://fixture.invalid",
                    "api_key":"synthetic","supported_models":["gpt-fixture"]},
                {"id":"oauth","preset":"chatgpt-codex-oauth-official-api",
                    "base_url":crate::protocol::chatgpt::codex_client::BASE_URL,
                    "request_client_profile":"codex_cli","supported_models":["gpt-fixture"],
                    "credentials":[{"id":"account","api_key":"synthetic"}]}
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    let mut candidates = store.resolve_candidates(Some("gpt-fixture"));
    candidates.sort_by_key(|candidate| candidate.provider_account_id.clone());
    assert_eq!(candidates.len(), 2);
    let req = responses::normalize_responses(json!({"model":"gpt-fixture","input":[]})).unwrap();
    let mut ctx = PipelineContext::new(req, None);
    ctx.native_wire = Some(std::sync::Arc::new(
        crate::protocol::codex_wire::NativeRequestWire {
            compact: true,
            native_session: None,
            websocket: None,
            connection: None,
            body: bytes::Bytes::new(),
            query: None,
            client_request_id: false,
            header_order: vec![],
        },
    ));
    let (kept, rows) = retain_native_tools(
        &mut ctx,
        candidates,
        Some(vec!["generic-row", "oauth-row"]),
        None,
    )
    .unwrap();
    assert_eq!(rows.unwrap(), ["oauth-row"]);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].provider_account_id, "oauth");
    assert_eq!(ctx.route_attempt_count(), 0);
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
