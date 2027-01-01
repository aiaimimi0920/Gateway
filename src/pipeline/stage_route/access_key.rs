//! Unified PostgreSQL access-key candidate resolution, stage-by-stage rejection tracking,
//! and precise failure classification.

use super::account_group::{
    account_group_candidates_unavailable_error, filter_candidate_pairs_by_account_group,
};
use super::candidate_policy::finalize_candidate_pairs_for_request;
use super::{dots, rejections, reservation, smart};
use crate::db;
use crate::error::GatewayError;
use crate::pipeline::PipelineContext;
use crate::protocol::{mimo, opencode};
use crate::routing::config::{RejectedCandidate, RouteAccountGroupConstraint};
use crate::state::AppState;
use std::sync::Arc;
use tracing::warn;

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_and_select(
    ctx: &mut PipelineContext,
    state: &Arc<AppState>,
    access_key_id: &str,
    model: Option<&str>,
    account_group_constraint: &RouteAccountGroupConstraint,
    key_groups: &Option<RouteAccountGroupConstraint>,
    dots_pin: Option<&crate::upstream::dots::ContinuationPin>,
    native_required: bool,
    reserve_auto_route: bool,
) -> Result<(), GatewayError> {
    let Some(pg_pool) = &state.pg_pool else {
        return Err(
            GatewayError::service_unavailable("统一 access key 路由依赖 PostgreSQL")
                .with_code("postgres_not_configured"),
        );
    };
    let requested_model =
        model.ok_or_else(|| GatewayError::bad_request("当前请求缺少模型标识，无法匹配访问表"))?;
    let estimated =
        crate::redis::usage_tracking::estimate_token_count(&ctx.canonical_req.messages_text())
            .max(1);
    let route_context = db::access::resolve_access_key_route_context_with_reservation(
        pg_pool,
        &state.redis_pool,
        access_key_id,
        requested_model,
        ctx.canonical_req.endpoint_kind,
        estimated,
        ctx.canonical_req.explicit_session_key.as_deref(),
        ctx.quota_credential_id.as_deref(),
    )
    .await?;

    let diag = route_context.diagnostics;
    ctx.route_authority_source = Some("postgres_access_catalog".to_string());
    ctx.access_projection_version = Some(diag.projection_version.clone());
    ctx.access_projection_cache_hit = Some(diag.projection_cache_hit);
    for rejected in &diag.rejected_candidates {
        if ctx.rejected_candidates.len() < 100 {
            ctx.rejected_candidates.push(rejected.clone());
        }
    }

    ctx.hosted_astra = route_context.hosted_astra;
    ctx.explicit_fallback_provider_ids = route_context
        .candidates
        .iter()
        .map(|row| row.provider_account_id.clone())
        .collect();

    let had_group_input = !route_context.route_candidates.is_empty();
    let (route_candidates, projected_candidates) = filter_candidate_pairs_by_account_group(
        account_group_constraint,
        route_context.route_candidates,
        route_context.candidates,
        |candidate| {
            push_stage_rejection(
                &mut ctx.rejected_candidates,
                candidate,
                "account_group",
                "account_group_restricted",
            )
        },
    );
    if had_group_input && route_candidates.is_empty() {
        if key_groups.is_some() {
            return Err(crate::access_key_groups::denied());
        }
        if let Some(error) = account_group_candidates_unavailable_error(
            account_group_constraint,
            Some(requested_model),
        ) {
            return Err(error);
        }
    }
    let (route_candidates, projected_candidates) = if mimo::has_plan(&route_candidates) {
        route_candidates
            .into_iter()
            .zip(projected_candidates)
            .filter(|(c, _)| mimo::not_metered(c))
            .unzip()
    } else {
        (route_candidates, projected_candidates)
    };
    let (route_candidates, projected_candidates) = if opencode::has_go_plan(&route_candidates) {
        route_candidates
            .into_iter()
            .zip(projected_candidates)
            .filter(|(c, _)| opencode::not_metered(c))
            .unzip()
    } else {
        (route_candidates, projected_candidates)
    };
    let (route_candidates, projected_candidates) = if native_required {
        (route_candidates, projected_candidates)
    } else {
        rejections::retain_queueable_pairs(
            ctx,
            state,
            route_candidates,
            projected_candidates,
            requested_model,
        )
    };

    if route_candidates.is_empty() {
        return Err(classify_empty_access_candidates(
            ctx,
            &diag,
            requested_model,
            key_groups.is_some(),
        ));
    }

    let finalized = finalize_candidate_pairs_for_request(
        &ctx.canonical_req,
        route_candidates,
        Some(projected_candidates),
        ctx.forced_upstream_protocol.as_deref(),
        |candidate| {
            push_stage_rejection(
                &mut ctx.rejected_candidates,
                candidate,
                "protocol_resolution",
                "protocol_not_supported",
            )
        },
    );
    let mut candidates = finalized.0;
    let rows = finalized
        .1
        .expect("hosted candidates carry their projection");
    if candidates.is_empty() && ctx.forced_upstream_protocol.is_some() {
        return Err(GatewayError::bad_request(
            "No eligible account supports the forced upstream protocol for this request.",
        )
        .with_code("debug_upstream_protocol_unavailable"));
    }

    // State loading annotates candidates in place. Keep the billing row paired even
    // when one credential appears under multiple upstream models.
    crate::db::apply_provider_credential_model_states_to_candidates(pg_pool, &mut candidates)
        .await?;
    let now = time::OffsetDateTime::now_utc();
    let (candidates, rows) = candidates
        .into_iter()
        .zip(rows)
        .filter(|(candidate, _)| {
            let cooling = candidate.cooldown_until.as_deref().is_some_and(|until| {
                time::OffsetDateTime::parse(until, &time::format_description::well_known::Rfc3339)
                    .is_ok_and(|expiry| expiry > now)
            });
            if cooling {
                push_stage_rejection(
                    &mut ctx.rejected_candidates,
                    candidate,
                    "model_health",
                    "credential_model_unavailable",
                );
            }
            !cooling
        })
        .unzip();

    (ctx.candidates, ctx.projected_access_candidates) = if native_required {
        let (candidates, rows) = dots::retain_native_tools(ctx, candidates, Some(rows), dots_pin)?;
        rejections::retain_queueable_pairs(
            ctx,
            state,
            candidates,
            rows.expect("hosted candidates carry their projection"),
            requested_model,
        )
    } else {
        (candidates, rows)
    };
    if let Some(pin) = dots_pin {
        dots::retain_projected(ctx, pin)?;
    }
    if ctx.candidates.is_empty() {
        warn!(
            req_id = %ctx.req_id,
            model = requested_model,
            endpoint_kind = ?ctx.canonical_req.endpoint_kind,
            rejected_count = ctx.rejected_candidates.len(),
            "all projected access candidates were filtered out during route finalization"
        );
        return Err(classify_empty_access_candidates(
            ctx,
            &diag,
            requested_model,
            key_groups.is_some(),
        ));
    }
    ctx.route_selection_strategy = Some("access_catalog".to_string());
    smart::apply(ctx, state).await?;
    if reserve_auto_route {
        let first = ctx.projected_access_candidates.first().cloned();
        reservation::reserve(ctx, state, first.as_ref()).await?;
    }
    Ok(())
}

fn push_stage_rejection(
    rejected: &mut Vec<RejectedCandidate>,
    candidate: &crate::routing::candidate::RouteCandidate,
    stage: &str,
    reason: &str,
) {
    if rejected.len() >= 100 {
        return;
    }
    let item = RejectedCandidate::from_candidate(candidate, reason).with_stage(stage);
    if !rejected.iter().any(|prev| {
        prev.provider_account_id == item.provider_account_id
            && prev.real_credential_ref == item.real_credential_ref
            && prev.stage == item.stage
            && prev.reason == item.reason
    }) {
        rejected.push(item);
    }
}

fn classify_empty_access_candidates(
    ctx: &PipelineContext,
    diag: &db::AccessRouteDiagnostics,
    requested_model: &str,
    has_key_groups: bool,
) -> GatewayError {
    // Account IDs, credential references and bundle membership belong in audit only.
    // 1. Zero rows in access projection for this (model, endpoint_kind).
    if diag.total_projected_rows_for_endpoint == 0 {
        if diag.other_endpoint_authorized {
            return GatewayError::bad_request(format!(
                "Model '{}' is authorized for this key, but not for endpoint '{:?}'.",
                requested_model, ctx.canonical_req.endpoint_kind
            ))
            .with_code("protocol_not_supported");
        }
        if !diag.unsynced_catalog_providers.is_empty() {
            return GatewayError::service_unavailable(format!(
                "Authorized provider capability catalog for model '{}' is disabled or unsynced.",
                requested_model
            ))
            .with_code("provider_catalog_not_synced");
        }
        let mut err = GatewayError::unauthorized(format!(
            "Access key is not authorized for model '{}'.",
            requested_model
        ));
        err.http_status = Some(403);
        return err.with_code("access_key_not_authorized");
    }

    // 2. Authorized rows existed, but all candidates were filtered at downstream stages.
    let reasons: Vec<&str> = ctx
        .rejected_candidates
        .iter()
        // Credentials outside the model allow-list were never eligible for this request.
        .filter(|r| r.reason != "model_not_supported")
        .map(|r| r.reason.as_str())
        .collect();
    let all_in =
        |allowed: &[&str]| !reasons.is_empty() && reasons.iter().all(|r| allowed.contains(r));

    if all_in(&["access_balance_exhausted"]) {
        return GatewayError::quota_exceeded(format!(
            "Access key balance is insufficient for model '{}'.",
            requested_model
        ))
        .with_code("access_balance_exhausted");
    }
    if all_in(&["credential_token_expired", "oauth_reauthorization_required"]) {
        return GatewayError::service_unavailable(format!(
            "Authorized credentials for model '{}' have expired tokens and require reauthorization.",
            requested_model
        ))
        .with_code("credential_token_expired");
    }
    if all_in(&[
        "account_disabled",
        "credential_inactive",
        "provider_not_found",
    ]) {
        return GatewayError::service_unavailable(format!(
            "All authorized accounts for model '{}' are disabled.",
            requested_model
        ))
        .with_code("authorized_candidates_disabled");
    }
    if all_in(&[
        "provider_cooling",
        "credential_cooling",
        "model_circuit_open",
        "credential_model_unavailable",
        "temporarily_unavailable",
        "site_health_route_restricted",
        "upstream_balance_unavailable",
    ]) {
        return GatewayError::service_unavailable(format!(
            "All authorized accounts for model '{}' are temporarily cooling or circuit-broken.",
            requested_model
        ))
        .with_code("authorized_candidates_cooling");
    }
    if all_in(&[
        "protocol_not_supported",
        "responses_native_mode_required",
        "responses_native_tools_required",
    ]) {
        return GatewayError::bad_request(format!(
            "No authorized candidate for model '{}' supports the requested protocol or endpoint.",
            requested_model
        ))
        .with_code("protocol_not_supported");
    }
    if all_in(&["upstream_client_restricted", "credential_auth_policy"]) {
        let mut err = GatewayError::unauthorized(format!(
            "All authorized candidates for model '{}' are restricted by upstream client policy.",
            requested_model
        ));
        err.http_status = Some(403);
        return err.with_code("upstream_client_restricted");
    }
    if has_key_groups {
        return GatewayError::service_unavailable(
            "Authorized upstream accounts are disabled or temporarily unavailable.",
        )
        .with_code("authorized_candidates_unavailable");
    }

    GatewayError::service_unavailable(format!(
        "当前 key 没有可用的访问候选 (model='{}').",
        requested_model
    ))
    .with_code("access_candidates_exhausted")
}
