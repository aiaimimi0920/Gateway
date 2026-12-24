//! One logical request owns all candidate/recovery send slots and one deadline.
//! No tasks are spawned: dropping the dispatch or stream cancels the shared owner.
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::time::{sleep_until, Instant};

use crate::error::{FallbackHint, GatewayError};
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind, MessageRole};

#[path = "request_budget_capacity.rs"]
mod capacity;
#[path = "request_budget_closeout.rs"]
mod closeout;
#[path = "request_budget_connect.rs"]
mod connect;
pub(crate) use closeout::CLOSEOUT_TIMEOUT;
#[path = "request_budget_stream.rs"]
mod stream;
#[path = "request_budget_wait.rs"]
mod wait;
pub(crate) use stream::AdmittedStream;
pub use stream::BudgetStream;

pub const MAX_REQUEST_ATTEMPTS: u32 = 6;
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone)]
pub struct RequestBudget(Arc<Mutex<State>>);

struct State {
    started_at: Instant,
    deadline: Option<Instant>,
    policy_configured: bool,
    wait_managed: bool,
    max_attempts: u32,
    attempts: u32,
    stop: Option<&'static str>,
    handed_off: bool,
    deadline_closeout: bool,
    last_error: Option<GatewayError>,
    rejected_conversation_fallback: bool,
    capacity_retry_available: bool,
    capacity_readmission_at: u32,
    connect_readmission_at: u32,
    connect_readmissions: u32,
    search_readmitted: bool,
    highest_fallback_hop_granted: u8,
    // Wire bridges may rewrite tool history; admission must remember the caller's request.
    unsafe_to_replay: bool,
    native_modes: Option<crate::protocol::responses::NativeModes>,
}

/// Conservatively disallow replay for create operations or any tool-bearing request.
/// This classifies replay risk, not whether the Gateway itself executes a tool.
pub fn replay_safe(req: &CanonicalRelayRequest) -> bool {
    safe_without_modes(req) && crate::protocol::responses::NativeModes::requested(req).is_none()
}

fn safe_without_modes(req: &CanonicalRelayRequest) -> bool {
    req.tools.is_empty()
        && req.tool_choice.is_none()
        && !req
            .messages
            .iter()
            .any(|message| !message.tool_calls.is_empty() || message.role == MessageRole::Tool)
        && !matches!(
            req.endpoint_kind,
            EndpointKind::ImagesGenerations
                | EndpointKind::ImagesEdits
                | EndpointKind::MusicGenerations
                | EndpointKind::VideosGenerations
                | EndpointKind::AudioSpeech
                | EndpointKind::AudioTranscriptions
                | EndpointKind::ResearchCreate
                | EndpointKind::SystemOne
        )
}

impl RequestBudget {
    pub fn for_request(req: &CanonicalRelayRequest) -> Self {
        let modes = crate::protocol::responses::NativeModes::requested(req);
        let safe = modes.is_none() && safe_without_modes(req);
        let budget = Self::new(if safe { MAX_REQUEST_ATTEMPTS } else { 1 }, REQUEST_TIMEOUT);
        let mut state = budget.0.lock();
        state.policy_configured = false;
        state.unsafe_to_replay = !safe;
        state.native_modes = modes;
        state.rejected_conversation_fallback = modes.is_none()
            && matches!(
                req.endpoint_kind,
                EndpointKind::Responses | EndpointKind::ChatCompletions
            );
        drop(state);
        budget
    }

    pub(crate) fn native_modes(&self) -> Option<crate::protocol::responses::NativeModes> {
        self.0.lock().native_modes
    }

    /// Trusted internal limits; inbound headers/body cannot reset this owner.
    pub fn new(max_attempts: u32, timeout: Duration) -> Self {
        let now = Instant::now();
        Self(Arc::new(Mutex::new(State {
            started_at: now,
            deadline: Some(now.checked_add(timeout).unwrap_or(now)),
            policy_configured: true,
            wait_managed: false,
            max_attempts,
            attempts: 0,
            stop: None,
            handed_off: false,
            deadline_closeout: false,
            last_error: None,
            rejected_conversation_fallback: false,
            capacity_retry_available: max_attempts > 1,
            capacity_readmission_at: 0,
            connect_readmission_at: 0,
            connect_readmissions: 0,
            search_readmitted: false,
            highest_fallback_hop_granted: 0,
            unsafe_to_replay: false,
            native_modes: None,
        })))
    }

    pub fn attempts(&self) -> u32 {
        self.0.lock().attempts
    }

    /// One extra, metered send after an explicit rejection before generation; never reset the deadline.
    pub(crate) fn allow_search_readmission(&self) -> bool {
        let mut s = self.0.lock();
        if s.native_modes.is_some()
            || s.search_readmitted
            || s.attempts == 0
            || s.attempts >= MAX_REQUEST_ATTEMPTS
            || check_lifetime(&mut s).is_err()
        {
            return false;
        }
        s.search_readmitted = true;
        s.max_attempts = s.max_attempts.max(s.attempts + 1);
        true
    }

    pub fn remaining_attempts(&self) -> u32 {
        let state = self.0.lock();
        state.max_attempts.saturating_sub(state.attempts)
    }

    /// The first trusted policy selects a duration; subsequent calls only tighten.
    /// All deadlines use the original start, never candidate/recovery time.
    /// Reuse the existing policy field; corrupt persisted policy fails closed.
    pub fn configure(
        &self,
        req: &CanonicalRelayRequest,
        timeout_seconds: Option<i32>,
    ) -> Result<(), GatewayError> {
        if timeout_seconds.is_some_and(|seconds| !(1..=900).contains(&seconds)) {
            return Err(GatewayError::bad_request(
                "totalRequestTimeoutSeconds must be between 1 and 900",
            )
            .with_code("invalid_request_budget_policy"));
        }
        let mut state = self.0.lock();
        if state.native_modes.is_some() || !safe_without_modes(req) {
            state.unsafe_to_replay = true;
            state.max_attempts = state.max_attempts.min(1);
            state.capacity_retry_available = false;
        }
        if let Some(seconds) = timeout_seconds {
            let deadline = state.started_at + Duration::from_secs(seconds as u64);
            state.deadline = Some(if state.policy_configured {
                state.deadline.map_or(deadline, |old| old.min(deadline))
            } else {
                deadline
            });
        }
        state.policy_configured = true;
        Ok(())
    }

    pub fn last_upstream_error(&self) -> Option<GatewayError> {
        self.0.lock().last_error.clone()
    }

    pub fn check(&self) -> Result<(), GatewayError> {
        check_state(&mut self.0.lock())
    }
    /// Remaining stages of an admitted attempt still obey stop/deadline/handoff, not a new slot.
    pub(crate) fn check_inflight(&self) -> Result<(), GatewayError> {
        check_lifetime(&mut self.0.lock())
    }

    /// Called only after successful admission, immediately before polling a real send.
    pub fn begin_attempt(&self) -> Result<(), GatewayError> {
        let mut state = self.0.lock();
        check_state(&mut state)?;
        state.attempts += 1;
        Ok(())
    }

    pub fn observe_error(&self, error: &GatewayError) {
        if error.request_budget_stop_reason().is_none() {
            self.0.lock().last_error = Some(error.clone());
        }
    }

    /// Only the outer candidate-switch boundary may grant this slot, not recovery.
    pub fn allow_rejected_candidate_fallback(&self, error: &GatewayError) {
        if error.native_transport.is_some() {
            if self.0.lock().rejected_conversation_fallback {
                self.allow_connect_readmission(error);
            }
            return;
        }
        if error.request_budget_stop_reason().is_none() {
            let mut state = self.0.lock();
            // Explicit admission refusals may advance; transport readmission is counted above.
            if state.rejected_conversation_fallback
                && state.stop.is_none()
                && !state.handed_off
                && state.attempts > 0
                && crate::error::is_explicit_admission_rejection(error)
            {
                state.max_attempts = state
                    .max_attempts
                    .max(state.attempts.saturating_add(1).min(MAX_REQUEST_ATTEMPTS));
            }
        }
    }

    /// Grants one pre-handoff attempt slot when advancing into a higher
    /// `ModelRoute.fallback_model` hop (`1..=4`) on conversation/embedding endpoints.
    pub(crate) fn allow_model_fallback_hop(
        &self,
        req: &CanonicalRelayRequest,
        next_hop: u8,
        error: &GatewayError,
    ) {
        if next_hop == 0
            || next_hop > 4
            || error.request_budget_stop_reason().is_some()
            || !matches!(
                req.endpoint_kind,
                EndpointKind::ChatCompletions
                    | EndpointKind::Responses
                    | EndpointKind::Messages
                    | EndpointKind::Completions
                    | EndpointKind::Embeddings
            )
        {
            return;
        }
        let mut state = self.0.lock();
        if state.native_modes.is_some() {
            return;
        }
        if (state.unsafe_to_replay || !replay_safe(req))
            && !(error.http_status == Some(404) && error.code.as_deref() == Some("model_not_found"))
            && !crate::error::is_explicit_admission_rejection(error)
        {
            return;
        }
        if state.stop.is_none()
            && !state.handed_off
            && state.attempts > 0
            && next_hop > state.highest_fallback_hop_granted
        {
            state.highest_fallback_hop_granted = next_hop;
            state.max_attempts = state.max_attempts.max(state.attempts.saturating_add(1));
        }
    }

    pub fn stopped_reason(&self) -> Option<&'static str> {
        self.0.lock().stop
    }

    pub(crate) fn admission_deadline(&self) -> Option<Instant> {
        self.0.lock().deadline
    }

    pub async fn run<T>(
        &self,
        future: impl Future<Output = Result<T, GatewayError>>,
    ) -> Result<T, GatewayError> {
        self.check()?;
        let mut cancellation = Cancellation {
            budget: self.clone(),
            armed: true,
        };
        let deadline = self.0.lock().deadline;
        let mut future = Box::pin(future);
        let result = tokio::select! {
            biased;
            _ = async { match deadline { Some(deadline) => sleep_until(deadline).await, None => std::future::pending().await } } => {
                self.closeout_after_deadline(future.as_mut()).await
            },
            result = future.as_mut() => {
                if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                    // Mark the cause before dropping a late stream/transport and its callbacks.
                    let error = self.stop("deadline");
                    drop(result);
                    Err(error)
                } else {
                    if result.is_ok() {
                        self.0.lock().handed_off = true;
                    }
                    result
                }
            }
        };
        drop(future);
        cancellation.armed = false;
        result
    }

    pub fn constrain_stream<S>(&self, inner: S) -> BudgetStream<S> {
        let deadline = {
            let mut state = self.0.lock();
            state.handed_off = true;
            state.deadline
        };
        BudgetStream::new(inner, self.clone(), deadline)
    }

    fn stop(&self, reason: &'static str) -> GatewayError {
        let mut state = self.0.lock();
        let reason = *state.stop.get_or_insert(reason);
        terminal_error(reason, state.last_error.as_ref())
    }

    fn mark_stopped(&self, reason: &'static str) {
        self.0.lock().stop.get_or_insert(reason);
    }
}

fn check_state(state: &mut State) -> Result<(), GatewayError> {
    check_lifetime(state)?;
    if state.attempts >= state.max_attempts {
        state.stop = Some("attempt_limit");
        return Err(terminal_error("attempt_limit", state.last_error.as_ref()));
    }
    Ok(())
}
fn check_lifetime(state: &mut State) -> Result<(), GatewayError> {
    if let Some(reason) = state.stop {
        return Err(terminal_error(reason, state.last_error.as_ref()));
    }
    if state.handed_off {
        return Err(terminal_error(
            "response_handed_off",
            state.last_error.as_ref(),
        ));
    }
    if state
        .deadline
        .is_some_and(|deadline| Instant::now() >= deadline)
    {
        state.stop = Some("deadline");
        Err(terminal_error("deadline", state.last_error.as_ref()))
    } else {
        Ok(())
    }
}

fn terminal_error(reason: &'static str, last: Option<&GatewayError>) -> GatewayError {
    // Preserve the upstream identity. A fixed Abort reason and HTTP headers expose
    // the Gateway stop separately; no request/credential data is appended.
    let mut error = last.cloned().unwrap_or_else(|| {
        GatewayError::service_unavailable("request budget exhausted").with_code("budget_exhausted")
    });
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: format!("budget_exhausted:{reason}"),
    };
    error
}

struct Cancellation {
    budget: RequestBudget,
    armed: bool,
}
impl Drop for Cancellation {
    fn drop(&mut self) {
        if self.armed {
            self.budget.mark_stopped("cancelled");
        }
    }
}
