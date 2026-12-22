//! Non-generating execution pipeline for Gemini `:countTokens` and
//! Anthropic Claude `POST /v1/messages/count_tokens`.
//!
//! Enforces Gateway authentication, read-only balance/entitlement status,
//! content filtering, model & account-group routing, strict native token-count
//! upstream eligibility, rate limits, request budgets, and `request_audits`
//! attribution without charging generation tokens, message credits, or cash.

use std::sync::{Arc, OnceLock};

use serde_json::Value;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::{
    cpa_scope, stage_auth, stage_filter, stage_finalize, stage_rate_limit, stage_route,
    PipelineContext,
};
use crate::access_balance::AccessBalanceStore;
use crate::error::{ErrorKind, GatewayError};
use crate::local_runtime::FinalizerGuard;
use crate::routing::candidate::RouteCandidate;
use crate::state::AppState;

const TOKEN_COUNT_SLOTS: usize = 256;
static TOKEN_COUNT_ADMISSION: OnceLock<Arc<Semaphore>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenCountProtocol {
    Gemini,
    Anthropic,
}

impl TokenCountProtocol {
    pub fn audit_operation(self) -> &'static str {
        match self {
            Self::Gemini => "gemini_count_tokens",
            Self::Anthropic => "anthropic_count_tokens",
        }
    }

    pub fn supports_candidate(self, candidate: &RouteCandidate) -> bool {
        if candidate.model_fallback_hop > 0 {
            return false;
        }
        match self {
            Self::Gemini => {
                crate::protocol::token_counting::gemini::supports_candidate(&candidate.payload)
            }
            Self::Anthropic => {
                crate::protocol::token_counting::anthropic::supports_candidate(&candidate.payload)
            }
        }
    }
}

struct AdmissionPermit {
    _permit: OwnedSemaphorePermit,
    _drain: Option<FinalizerGuard>,
}

pub async fn run(
    mut ctx: PipelineContext,
    protocol: TokenCountProtocol,
    state: &Arc<AppState>,
) -> Result<Value, GatewayError> {
    if let Err(error) = stage_auth::run(&mut ctx, state).await {
        stage_finalize::run_failure(&error, &ctx, state).await;
        return Err(sanitize_public_error(error));
    }

    let admission = acquire_admission(&ctx, state).await?;
    stage_finalize::begin_request_audit(&mut ctx, state).await;

    let result = execute_authenticated(&mut ctx, protocol, state).await;
    let sanitized = result.map_err(sanitize_public_error);
    stage_finalize::finish_token_count_audit(&ctx, &sanitized, protocol.audit_operation(), state)
        .await;
    drop(admission);
    sanitized
}

async fn acquire_admission(
    ctx: &PipelineContext,
    state: &Arc<AppState>,
) -> Result<AdmissionPermit, GatewayError> {
    ctx.request_budget.check()?;
    let limit = TOKEN_COUNT_ADMISSION
        .get_or_init(|| Arc::new(Semaphore::new(TOKEN_COUNT_SLOTS)))
        .clone();
    let mut cancelled = ctx.caller_cancel.clone();
    let deadline = ctx.request_budget.admission_deadline();
    let permit = tokio::select! {
        biased;
        _ = state.shutdown.wait() => return Err(ctx.request_budget.cancel_shutdown()),
        _ = async {
            match cancelled.as_mut() {
                Some(cancel) => while !*cancel.borrow_and_update() {
                    if cancel.changed().await.is_err() { break; }
                },
                None => std::future::pending().await,
            }
        } => return Err(ctx.request_budget.cancel_caller()),
        _ = async {
            match deadline {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        } => {
            return Err(ctx.request_budget.check().err().unwrap_or_else(|| {
                GatewayError::service_unavailable("Lifecycle admission deadline elapsed")
            }));
        },
        permit = limit.acquire_owned() => permit.map_err(|_| {
            GatewayError::service_unavailable("Lifecycle admission unavailable")
        })?,
    };
    let drain = state
        .local_runtime
        .as_ref()
        .map(|local| local.track_finalizer());
    Ok(AdmissionPermit {
        _permit: permit,
        _drain: drain,
    })
}

async fn execute_authenticated(
    ctx: &mut PipelineContext,
    protocol: TokenCountProtocol,
    state: &Arc<AppState>,
) -> Result<Value, GatewayError> {
    check_read_only_balance(ctx, state).await?;
    stage_filter::enforce_content(ctx, state)?;
    stage_route::select_for_durable_reservation(ctx, state).await?;
    stage_rate_limit::run(ctx, state).await?;

    ctx.request_budget.configure(
        &ctx.canonical_req,
        ctx.route_policy_config
            .as_ref()
            .and_then(|p| p.total_request_timeout_seconds),
    )?;
    ctx.request_budget.check()?;

    let eligible_indices = collect_eligible_candidates(ctx, protocol, state).await?;
    if eligible_indices.is_empty() {
        let model = ctx
            .canonical_req
            .requested_model
            .as_deref()
            .unwrap_or("unknown");
        return Err(GatewayError::bad_request(format!(
            "No upstream supporting native exact token counting is available for model `{model}`"
        ))
        .with_code("token_counting_not_supported"));
    }

    dispatch_candidates(ctx, protocol, &eligible_indices, state).await
}

async fn check_read_only_balance(
    ctx: &PipelineContext,
    state: &Arc<AppState>,
) -> Result<(), GatewayError> {
    let Some(session) = ctx.session.as_ref() else {
        return Ok(());
    };
    let Some(access_key_id) = session.access_key_id.as_deref() else {
        return Ok(());
    };
    if session.access_key_kind.as_deref() == Some("auto_route") {
        return Ok(());
    }
    let decision = AccessBalanceStore::from_state(state)?
        .evaluate(access_key_id, 0)
        .await?;
    if !decision.allowed {
        return Err(
            GatewayError::quota_exceeded("当前 key 的额度不足").with_code(
                decision
                    .reason
                    .unwrap_or_else(|| "balance_not_allowed".to_string()),
            ),
        );
    }
    Ok(())
}

async fn collect_eligible_candidates(
    ctx: &PipelineContext,
    protocol: TokenCountProtocol,
    state: &Arc<AppState>,
) -> Result<Vec<usize>, GatewayError> {
    let is_auto_route = ctx
        .session
        .as_ref()
        .and_then(|s| s.access_key_kind.as_deref())
        == Some("auto_route");
    let balance_store = if is_auto_route && state.pg_pool.is_some() {
        Some(AccessBalanceStore::from_state(state)?)
    } else {
        None
    };

    let mut indices = Vec::new();
    for (idx, candidate) in ctx.candidates.iter().enumerate() {
        if !protocol.supports_candidate(candidate) {
            continue;
        }
        if !ctx.provider_allowed_for_send(&candidate.provider_account_id) {
            continue;
        }
        if let (Some(store), Some(projected)) =
            (&balance_store, ctx.projected_access_candidates.get(idx))
        {
            let decision = store.evaluate(&projected.source_access_key_id, 0).await?;
            if !decision.allowed {
                continue;
            }
        }
        indices.push(idx);
    }
    Ok(indices)
}

async fn dispatch_candidates(
    ctx: &mut PipelineContext,
    protocol: TokenCountProtocol,
    eligible_indices: &[usize],
    state: &Arc<AppState>,
) -> Result<Value, GatewayError> {
    let requested_model = ctx
        .canonical_req
        .requested_model
        .clone()
        .unwrap_or_default();
    let mut last_error: Option<GatewayError> = None;

    for (pos, &idx) in eligible_indices.iter().enumerate() {
        if state.shutdown.is_requested() {
            return Err(ctx.request_budget.cancel_shutdown());
        }
        ctx.request_budget.check()?;

        let candidate = ctx.candidates[idx].clone();
        let upstream_model = candidate
            .upstream_model
            .clone()
            .unwrap_or_else(|| requested_model.clone());

        let mut gate =
            stage_rate_limit::provider_attempt_gate(ctx, state, &candidate.provider_account_id)?
                .with_audit_candidate(&candidate, &upstream_model);
        gate.clear_sticky_scope();

        if let Err(err) = gate.admit().await {
            last_error = Some(err);
            continue;
        }
        gate.begin_attempt()?;
        crate::debug_audit::candidate(&candidate, &upstream_model);

        let wire = ctx.native_wire.clone();
        let req = ctx.canonical_req.clone();
        let headers = ctx.request_headers.clone();
        let (upstream_status, outcome) = cpa_scope::within_identity(ctx, async {
            match protocol {
                TokenCountProtocol::Gemini => {
                    state
                        .upstream_client
                        .execute_gemini_count_tokens(
                            &candidate.payload,
                            &req,
                            &upstream_model,
                            Some(&headers),
                        )
                        .await
                }
                TokenCountProtocol::Anthropic => {
                    state
                        .upstream_client
                        .execute_anthropic_count_tokens(
                            &candidate.payload,
                            &req,
                            &upstream_model,
                            Some(&headers),
                            wire.as_deref(),
                        )
                        .await
                }
            }
        })
        .await;

        ctx.observed_upstream_status = Some(upstream_status);

        match outcome {
            Ok(body) => {
                gate.finish_success();
                record_winner(ctx, idx, &candidate, &upstream_model);
                return Ok(body);
            }
            Err(error) => {
                gate.observe_error(&error);
                gate.finish_error(&error);
                let abort_immediately = matches!(
                    error.kind,
                    ErrorKind::BadRequest | ErrorKind::ContentFilter | ErrorKind::ContextLength
                );
                let mapped = map_upstream_error(error);
                if abort_immediately || pos + 1 >= eligible_indices.len() {
                    return Err(mapped);
                }
                last_error = Some(mapped);
            }
        }
    }

    Err(last_error.unwrap_or_else(|| {
        GatewayError::service_unavailable("Token-counting upstream candidates exhausted")
    }))
}

fn record_winner(
    ctx: &mut PipelineContext,
    idx: usize,
    candidate: &RouteCandidate,
    upstream_model: &str,
) {
    ctx.selected_provider_id = Some(candidate.provider_account_id.clone());
    ctx.selected_provider_credential_id = candidate.provider_credential_id.clone();
    ctx.selected_real_credential_ref = candidate
        .provider_credential_id
        .clone()
        .or_else(|| candidate.payload.credential_id.clone());
    ctx.selected_provider_label = Some(candidate.label.clone());
    ctx.selected_adapter = Some(candidate.adapter.clone());
    ctx.selected_protocol_profile = Some(candidate.protocol_profile.clone());
    ctx.selected_execution_mode = Some(
        match candidate.resolved_execution_mode {
            crate::routing::candidate::ProviderExecutionMode::DirectHttp => "direct_http",
            crate::routing::candidate::ProviderExecutionMode::BrowserBacked => "browser_backed",
        }
        .to_string(),
    );
    ctx.selected_model_alias = candidate.model_alias.clone();
    ctx.resolved_model = Some(upstream_model.to_string());
    if let Some(projected) = ctx.projected_access_candidates.get(idx) {
        ctx.source_access_key_id = Some(projected.source_access_key_id.clone());
        ctx.selected_platform_access_id = Some(projected.platform_access_id.clone());
    }
}

fn map_upstream_error(mut error: GatewayError) -> GatewayError {
    // Never surface an upstream provider's credential rejection as a caller 401.
    if error.kind == ErrorKind::Authentication {
        return GatewayError {
            kind: ErrorKind::ServerError,
            message: "Upstream token-counting provider authentication failed".to_string(),
            code: Some("upstream_authentication_failed".to_string()),
            http_status: Some(502),
            retryable: false,
            fallback_hint: crate::error::FallbackHint::FallbackProvider {
                reason: "Upstream credential rejected".to_string(),
            },
            provider_name: None,
            upstream_retry_after_ms: None,
            native_transport: None,
            luma_generation_failure: None,
        };
    }
    if matches!(error.http_status, Some(404 | 405 | 501)) {
        error.message =
            "Upstream provider does not support native exact token counting for this model"
                .to_string();
        error.code = Some("token_counting_not_supported".to_string());
    }
    sanitize_public_error(error)
}

fn sanitize_public_error(mut error: GatewayError) -> GatewayError {
    error.provider_name = None;
    error.message = crate::error::sanitize_provider_error_message(&error.message);
    error
}
