//! Admission and terminal storage retain ownership on caller Drop; generation stays in the caller task.
use super::{
    cpa_scope, stage_auth, stage_filter, stage_finalize, stage_rate_limit, stage_route,
    PipelineContext, PipelineOutput,
};
use crate::{error::GatewayError, local_runtime::FinalizerGuard, state::AppState};
use futures::FutureExt;
use std::any::Any;
use std::panic::AssertUnwindSafe;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, OnceLock,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const LIFECYCLE_SLOTS: usize = 512;
static ADMISSION: OnceLock<Arc<Semaphore>> = OnceLock::new();
#[cfg(feature = "line-dots-cloud-session-api")]
static HOSTED_SEARCH_ADMISSION: OnceLock<Arc<Semaphore>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Audit,
    Filter,
    Route,
    RateLimit,
    Cash,
    RouteUnreserved,
    AutoReserve,
}
mod stored_create;
pub(crate) use stored_create::run as run_stored_create;
struct Lifetime {
    _permit: OwnedSemaphorePermit,
    _drain: Option<FinalizerGuard>,
}
struct Owner {
    ctx: Option<Box<PipelineContext>>,
    state: Arc<AppState>,
    lifetime: Option<Lifetime>,
    #[cfg(test)]
    hooks: test_support::Hooks,
}

pub(super) async fn run(
    ctx: PipelineContext,
    state: &Arc<AppState>,
) -> Result<PipelineOutput, GatewayError> {
    run_with_admission(
        ctx,
        state,
        ADMISSION
            .get_or_init(|| Arc::new(Semaphore::new(LIFECYCLE_SLOTS)))
            .clone(),
    )
    .await
}

#[cfg(feature = "line-dots-cloud-session-api")]
pub(super) async fn run_hosted_search(
    ctx: PipelineContext,
    state: &Arc<AppState>,
) -> Result<PipelineOutput, GatewayError> {
    debug_assert_eq!(
        ctx.canonical_req.endpoint_kind,
        crate::protocol::canonical::EndpointKind::Search
    );
    // Buffered parents hold a public lifecycle permit while awaiting search.
    // Do not wait on that same pool from inside a parent.
    run_with_admission(
        ctx,
        state,
        HOSTED_SEARCH_ADMISSION
            .get_or_init(|| Arc::new(Semaphore::new(16)))
            .clone(),
    )
    .await
}

async fn run_with_admission(
    mut ctx: PipelineContext,
    state: &Arc<AppState>,
    limit: Arc<Semaphore>,
) -> Result<PipelineOutput, GatewayError> {
    let auth = super::perf::span(super::perf::Stage::Auth);
    let authenticated = stage_auth::run(&mut ctx, state).await;
    drop(auth);
    if let Err(error) = authenticated {
        stage_finalize::run_failure(&error, &ctx, state).await;
        return Err(error);
    }
    run_authenticated(ctx, state, limit).await
}

// Only an internal fixed question can enter here. No HTTP header selects this identity.
pub(crate) async fn run_availability_probe(
    state: &Arc<AppState>,
    model: &str,
    evidence: crate::model_availability::Evidence,
) -> Result<PipelineOutput, GatewayError> {
    let request = crate::protocol::responses::normalize_responses(serde_json::json!({
        "model": model, "stream": true, "store": false,
        "input": [{"role":"user","content":[{"type":"input_text","text":"法国的首都在哪里"}]}]
    }))?;
    let mut ctx = PipelineContext::new(request, None);
    ctx.availability_probe = Some(evidence);
    ctx.pre_model_mapping_checked = true;
    ctx.session = Some(crate::auth::session::AuthenticatedSession {
        project_id: "gateway-model-availability".into(),
        tenant_id: "gateway-internal".into(),
        user_id: None,
        credential_ref: None,
        scopes: Vec::new(),
        api_key_id: None,
        user_credential_id: None,
        access_key_id: None,
        access_key_kind: None,
    });
    run_authenticated(
        ctx,
        state,
        ADMISSION
            .get_or_init(|| Arc::new(Semaphore::new(LIFECYCLE_SLOTS)))
            .clone(),
    )
    .await
}

async fn run_authenticated(
    ctx: PipelineContext,
    state: &Arc<AppState>,
    limit: Arc<Semaphore>,
) -> Result<PipelineOutput, GatewayError> {
    let mut owner = Owner::begin(ctx, state, limit).await?;
    const ADMISSION_STAGES: &[Stage] = &[
        Stage::Audit,
        Stage::Filter,
        Stage::Route,
        Stage::RateLimit,
        Stage::Cash,
    ];
    let (next, result) = owner.steps(ADMISSION_STAGES).await?;
    owner = next;
    if let Err(error) = result {
        return owner.finish(Err(error)).await;
    }
    if let Err(error) = owner.check() {
        return owner.finish(Err(error)).await;
    }
    let state = owner.state.clone();
    // No spawn here: dropping the caller must drop the actual HTTP/body/generation owner first.
    let ctx = owner.ctx.as_mut().unwrap();
    let start = ctx.started_at;
    let sending = Box::pin(cpa_scope::send(ctx, &state));
    let output = if super::perf::enabled() {
        super::perf::ORIGIN.scope(start, sending).await
    } else {
        sending.await
    };
    // No await may separate an SSE output from handoff, or stream and Owner could both refund.
    owner.finish(output).await
}

impl Owner {
    async fn begin(
        ctx: PipelineContext,
        state: &Arc<AppState>,
        limit: Arc<Semaphore>,
    ) -> Result<Self, GatewayError> {
        ctx.request_budget.check()?;
        let mut cancelled = ctx.caller_cancel.clone();
        let deadline = ctx.request_budget.admission_deadline();
        // Limit admitted lifecycles, not only SQL tasks. Waiting callers have made no reservation.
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
            _ = async { match deadline { Some(at) => tokio::time::sleep_until(at).await, None => std::future::pending().await } } => {
                return Err(ctx.request_budget.check().err().unwrap_or_else(|| GatewayError::service_unavailable("Lifecycle admission deadline elapsed")));
            },
            permit = limit.acquire_owned() => permit.map_err(|_| GatewayError::service_unavailable("Lifecycle admission unavailable"))?,
        };
        let drain = state
            .local_runtime
            .as_ref()
            .map(|local| local.track_finalizer());
        Ok(Self {
            ctx: Some(Box::new(ctx)),
            state: state.clone(),
            lifetime: Some(Lifetime {
                _permit: permit,
                _drain: drain,
            }),
            #[cfg(test)]
            hooks: test_support::capture(),
        })
    }
    fn check(&self) -> Result<(), GatewayError> {
        let ctx = self.ctx.as_ref().unwrap();
        if self.state.shutdown.is_requested() {
            return Err(ctx.request_budget.cancel_shutdown());
        }
        if ctx
            .caller_cancel
            .as_ref()
            .is_some_and(|cancel| *cancel.borrow() || cancel.has_changed().is_err())
        {
            return Err(ctx.request_budget.cancel_caller());
        }
        ctx.request_budget.check()
    }
    async fn run_stage_catching_unwind(&mut self, stage: Stage) -> Result<(), GatewayError> {
        #[cfg(test)]
        let hooks = self.hooks.clone();
        #[cfg(test)]
        hooks.before(stage).await;
        let state = self.state.clone();
        let ctx = self.ctx.as_mut().unwrap();
        let stage_fut = async {
            match stage {
                Stage::Audit => {
                    let _timer = super::perf::span(super::perf::Stage::Audit);
                    stage_finalize::begin_request_audit(ctx, &state).await;
                    Ok(())
                }
                Stage::Filter => Box::pin(stage_filter::run(ctx, &state)).await,
                Stage::Route => {
                    let _timer = super::perf::span(super::perf::Stage::Route);
                    Box::pin(stage_route::run(ctx, &state)).await
                }
                Stage::RateLimit => Box::pin(stage_rate_limit::run(ctx, &state)).await,
                Stage::Cash => Box::pin(crate::cash_billing::admission::prepare(ctx, &state)).await,
                Stage::RouteUnreserved => {
                    Box::pin(stage_route::select_for_durable_reservation(ctx, &state)).await
                }
                Stage::AutoReserve => stage_route::reserve_preselected_auto(ctx, &state).await,
            }
        };
        let result = match AssertUnwindSafe(stage_fut).catch_unwind().await {
            Ok(result) => result,
            Err(panic_payload) => Err(GatewayError::server_error(format!(
                "Request admission task failed: {}",
                format_panic_payload(panic_payload.as_ref())
            ))),
        };
        #[cfg(test)]
        hooks.after(stage).await;
        result
    }
    async fn steps(
        mut self,
        stages: &'static [Stage],
    ) -> Result<(Self, Result<(), GatewayError>), GatewayError> {
        struct WaiterGuard(Arc<AtomicBool>);
        impl Drop for WaiterGuard {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let waiter_dropped = Arc::new(AtomicBool::new(false));
        let _waiter_guard = WaiterGuard(Arc::clone(&waiter_dropped));
        // Run all admission stages in a single spawned task instead of N sequential
        // tokio::spawn hops while still retaining ownership if the caller drops mid-SQL.
        tokio::spawn(crate::debug_audit::scope(
            crate::debug_audit::current(),
            async move {
                for &stage in stages {
                    if waiter_dropped.load(Ordering::Acquire) {
                        return (
                            self,
                            Err(GatewayError::server_error("Request admission cancelled")),
                        );
                    }
                    if let Err(error) = self.check() {
                        return (self, Err(error));
                    }
                    let result = self.run_stage_catching_unwind(stage).await;
                    if let Err(error) = result {
                        return (self, Err(error));
                    }
                }
                (self, Ok(()))
            },
        ))
        .await
        .map_err(|_| GatewayError::server_error("Request admission task failed"))
    }
    async fn step(
        mut self,
        stage: Stage,
    ) -> Result<(Self, Result<(), GatewayError>), GatewayError> {
        // Return the armed guard itself. A completed but unclaimed output still owns cancellation.
        tokio::spawn(crate::debug_audit::scope(
            crate::debug_audit::current(),
            async move {
                let result = self.run_stage_catching_unwind(stage).await;
                #[cfg(test)]
                self.hooks.returning();
                (self, result)
            },
        ))
        .await
        .map_err(|_| GatewayError::server_error("Request admission task failed"))
    }
    async fn finish(
        mut self,
        result: Result<PipelineOutput, GatewayError>,
    ) -> Result<PipelineOutput, GatewayError> {
        let ctx = self.ctx.take().unwrap();
        if let Some(trace) = crate::debug_audit::current() {
            trace.event(
                "pipeline",
                serde_json::json!({
                    "mappedFrom": ctx.pre_mapped_from_model,
                    "clientCacheControl": ctx.client_has_cache_control,
                    "automaticCacheControl": ctx.auto_cache_applied,
                    "routeAttempts": ctx.route_attempt_count(),
                    "mode": ctx.selected_execution_mode,
                    "ok": result.is_ok(),
                }),
                bytes::Bytes::new(),
            );
        }
        if matches!(&result, Ok(PipelineOutput::Sse(_))) {
            // TrackedStream already owns audit/quota/cash snapshots. Never create a second finalizer.
            drop(ctx);
            return result;
        }
        let state = self.state.clone();
        let lifetime = self.lifetime.take();
        let debug = crate::debug_audit::current();
        #[cfg(test)]
        let hooks = self.hooks.clone();
        // Normal terminal submission consumes cancellation responsibility before the first await.
        tokio::spawn(async move {
            #[cfg(test)]
            hooks.terminal().await;
            let _timer = super::perf::span(super::perf::Stage::Finalize);
            let result = match result {
                Ok(PipelineOutput::Json(body)) => {
                    crate::debug_audit::scope(
                        debug,
                        stage_finalize::run(Some(&body), &ctx, &state),
                    )
                    .await;
                    Ok(PipelineOutput::Json(body))
                }
                Ok(PipelineOutput::Binary(body)) => {
                    stage_finalize::run_non_json_success(&ctx, &state).await;
                    Ok(PipelineOutput::Binary(body))
                }
                Ok(PipelineOutput::Sse(_)) => unreachable!("SSE transfers ownership synchronously"),
                Err(error) => {
                    stage_finalize::run_failure(&error, &ctx, &state).await;
                    Err(error)
                }
            };
            // CashGuard Drop can register its existing idempotent fallback before drain is released.
            drop(ctx);
            drop(lifetime);
            result
        })
        .await
        .map_err(|_| GatewayError::server_error("Request finalization task failed"))?
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        let Some(ctx) = self.ctx.take() else {
            return;
        };
        let lifetime = self.lifetime.take();
        let state = self.state.clone();
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            tracing::warn!("Request cancellation storage needs an active runtime");
            return;
        };
        runtime.spawn(async move {
            stage_finalize::run_cancelled(&ctx, &state).await;
            drop(ctx);
            drop(lifetime);
        });
    }
}

fn format_panic_payload(payload: &(dyn Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "unknown panic payload"
    }
}

#[cfg(test)]
#[path = "lifecycle_cash_tests.rs"]
mod cash_tests;
#[cfg(test)]
#[path = "lifecycle_handoff_tests.rs"]
mod handoff_tests;
#[cfg(test)]
#[path = "lifecycle_debug_tests.rs"]
mod lifecycle_debug;
#[cfg(test)]
#[path = "lifecycle_native_stream_tests.rs"]
mod native_stream_tests;
#[cfg(test)]
#[path = "lifecycle_test_support.rs"]
mod test_support;
#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
