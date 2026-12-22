//! Only the send-start seam consumes an admitted request's shared attempt slot.
use super::ProviderAttemptGate;
use crate::error::GatewayError;
use crate::retry::{execute_deciding, should_retry, RetryAttemptObservation, RetryPolicy};
#[cfg(test)]
#[path = "connect_proxy_tests.rs"]
mod connect_proxy_tests;
#[path = "connect_recovery.rs"]
mod connect_recovery;
#[cfg(test)]
#[path = "connect_recovery_tests.rs"]
mod connect_tests;

impl ProviderAttemptGate {
    pub fn check_remaining(&self) -> Result<(), GatewayError> {
        self.request_budget.check()
    }

    pub fn begin_attempt(&self) -> Result<(), GatewayError> {
        self.reserve_attempt()?;
        self.record_attempt();
        Ok(())
    }

    fn reserve_attempt(&self) -> Result<(), GatewayError> {
        if let Some(circuit) = &self.circuit {
            circuit.begin()?;
        }
        if let Err(error) = self.request_budget.begin_attempt() {
            self.finish_neutral();
            return Err(error);
        }
        Ok(())
    }

    fn record_attempt(&self) {
        if let Some(trace) = crate::debug_audit::current() {
            trace.event(
                "send_start",
                serde_json::json!({
                    "provider": self.provider_account_id,
                    "account": self.provider_credential_ref.as_ref().map(|id| trace.tag(id.as_bytes())),
                }),
                bytes::Bytes::new(),
            );
        }
        self.attempt_audit.record();
        self.smart_routing.begin_account_request(
            self.sticky_scope.as_deref(),
            &self.requested_model,
            &self.provider_account_id,
            self.provider_credential_ref.as_deref(),
            self.req_id,
        );
        self.outbound_attempt_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut attempted = self.attempted_provider_ids.lock();
        if !attempted
            .iter()
            .any(|value| value == &self.provider_account_id)
        {
            attempted.push(self.provider_account_id.clone());
        }
    }

    pub(in crate::pipeline) fn cursor_remote_reserve(&self) -> Result<(), GatewayError> {
        self.reserve_attempt()
    }

    pub(in crate::pipeline) fn cursor_remote_sent(&self) {
        self.record_attempt();
    }

    pub fn observe_error(&self, error: &GatewayError) {
        self.prepare_error(error);
        self.request_budget.observe_error(error);
        if provider_failed(error) {
            self.smart_routing
                .outcome(&self.provider_account_id, &self.requested_model, false);
        }
    }

    pub(crate) fn finish_error(&self, error: &GatewayError) {
        self.prepare_error(error);
        if provider_failed(error) {
            self.release_failed_sticky();
        }
    }

    pub(crate) fn finish_success(&self) {
        self.finish_circuit(crate::routing::model_circuit::Outcome::Success);
    }
    pub(crate) fn finish_neutral(&self) {
        self.finish_circuit(crate::routing::model_circuit::Outcome::Neutral);
    }
    pub(crate) fn finish_stream_failure(&self) {
        self.finish_circuit(crate::routing::model_circuit::Outcome::TransportFailure(0));
    }
    fn finish_circuit(&self, outcome: crate::routing::model_circuit::Outcome) {
        if let Some(circuit) = &self.circuit {
            circuit.finish(outcome);
        }
    }
    fn prepare_error(&self, error: &GatewayError) -> GatewayError {
        if error.native_transport.is_some() {
            // A local egress incident must not open an account/model failure circuit.
            self.finish_neutral();
            return error.clone();
        }
        self.circuit
            .as_ref()
            .map_or_else(|| error.clone(), |circuit| circuit.finish_error(error))
    }

    pub(crate) fn release_failed_sticky(&self) {
        self.smart_routing.release_failed_request(
            self.sticky_scope.as_deref(),
            &self.requested_model,
            &self.provider_account_id,
            self.req_id,
        );
    }

    pub fn observe_result<T>(&self, result: &Result<T, GatewayError>) {
        if let Err(error) = result {
            self.observe_error(error);
        }
    }

    pub async fn execute_observed<T, F, Fut, O>(
        &self,
        f: F,
        observe: O,
        policy: &RetryPolicy,
    ) -> Result<T, GatewayError>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<T, GatewayError>>,
        O: for<'a> FnMut(RetryAttemptObservation<'a>),
    {
        self.execute_with_capacity_retry(f, observe, policy, false)
            .await
    }

    /// Only pre-handoff nonsticky streaming may add a capacity-only retry to its
    /// zero normal-retry policy. Explicit adapter replay prohibitions stay intact.
    pub(crate) async fn execute_with_capacity_retry<T, F, Fut, O>(
        &self,
        mut f: F,
        mut observe: O,
        policy: &RetryPolicy,
        capacity_only_retry: bool,
    ) -> Result<T, GatewayError>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<T, GatewayError>>,
        O: for<'a> FnMut(RetryAttemptObservation<'a>),
    {
        let normal_retries = policy.max_retries;
        let connect_recovery = connect_recovery::ConnectRecovery::new();
        let mut policy = policy.clone();
        policy.max_retries = (if capacity_only_retry {
            policy.max_retries.max(1)
        } else {
            policy.max_retries
        })
        .min(self.request_budget.remaining_attempts().saturating_sub(1) as usize);
        let replay_retries = policy.max_retries;
        policy.max_retries = policy.max_retries.max(connect_recovery::MAX_RETRIES);
        use std::sync::atomic::Ordering;
        let deferred = super::quota_send::Scope::for_gate(self);
        execute_deciding(
            || {
                // Native dispatch futures can be large; keep retry-frame moves bounded
                // without spawning a task or changing cancellation ownership.
                let future = Box::pin(f());
                async {
                    super::quota_send::run(deferred.as_ref(), future)
                        .await
                        .map_err(|error| self.prepare_error(&error))
                }
            },
            || async {
                connect_recovery.check()?;
                self.admit().await?;
                connect_recovery.check()
            },
            || {
                if let Some(scope) = &deferred {
                    scope.started.store(false, Ordering::Relaxed);
                    self.check_remaining()
                } else {
                    self.begin_attempt()
                }
            },
            |observation| {
                if deferred
                    .as_ref()
                    .is_some_and(|scope| !scope.started.load(Ordering::Relaxed))
                {
                    return;
                }
                if let Some(trace) = crate::debug_audit::current() {
                    trace.event(
                        "attempt_result",
                        serde_json::json!({
                            "retry": observation.is_retry, "success": observation.succeeded,
                            "latencyMs": observation.latency_ms,
                            "errorKind": observation.error.map(|e| format!("{:?}", e.kind)),
                            "httpStatus": observation.error.and_then(|e| e.http_status),
                            "retryable": observation.error.map(|e| e.retryable),
                        }),
                        bytes::Bytes::new(),
                    );
                }
                if let Some(error) = observation.error {
                    // Synthetic cancellation belongs to metrics, not the last real failure.
                    if error.code.as_deref() != Some("attempt_cancelled") {
                        self.observe_error(error);
                    }
                }
                observe(observation);
            },
            |error, attempt| {
                if deferred
                    .as_ref()
                    .is_some_and(|scope| !scope.started.load(Ordering::Relaxed))
                {
                    return false;
                }
                if error.native_transport.is_some() {
                    return connect_recovery.remember(error)
                        && self.request_budget.allow_connect_readmission(error);
                }
                if crate::upstream::web_search_compat::take_retry(error) {
                    return self.request_budget.allow_search_readmission();
                }
                attempt < replay_retries
                    && should_retry(error, &policy)
                    && if error.kind == crate::error::ErrorKind::ModelCapacity {
                        self.request_budget.claim_capacity_retry(error)
                    } else {
                        attempt < normal_retries
                    }
            },
            &policy,
        )
        .await
    }
}

fn provider_failed(error: &GatewayError) -> bool {
    error.native_transport.is_none()
        && !crate::protocol::sap_aicore::errors::neutral(error)
        && !crate::upstream::vercel_credit_guard::local_denial(error)
        && !crate::upstream::cloudflare_neuron_guard::local_denial(error)
        && error.request_budget_stop_reason().is_none()
        && !matches!(
            error.code.as_deref(),
            Some(
                "attempt_cancelled"
                    | "upstream_credential_unavailable"
                    | "rate_limit_admission_indeterminate"
                    | "model_circuit_open"
                    | "site_health_route_restricted"
                    | "capacity_backoff_registry_full"
            )
        )
        && !matches!(
            error.kind,
            crate::error::ErrorKind::BadRequest
                | crate::error::ErrorKind::ContextLength
                | crate::error::ErrorKind::ContentFilter
                | crate::error::ErrorKind::ModelCapacity
        )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn gate() -> ProviderAttemptGate {
        ProviderAttemptGate {
            req_id: uuid::Uuid::new_v4(),
            redis_pool: crate::redis::pool::disabled_pool().unwrap(),
            local_limits: None,
            rules: Vec::new(),
            outbound_attempt_count: Default::default(),
            attempted_provider_ids: Default::default(),
            attempt_audit: Default::default(),
            provider_account_id: "diagnostic-provider".into(),
            provider_credential_ref: None,
            request_budget: crate::pipeline::request_budget::RequestBudget::new(
                6,
                std::time::Duration::from_secs(30),
            ),
            smart_routing: Default::default(),
            sticky_scope: Some("diagnostic-session".into()),
            requested_model: "fixture-model".into(),
            eligibility: None,
            circuit: None,
            defer_until_quota: false,
        }
    }

    #[test]
    fn cursor_remote_reserved_attempt_has_no_audit_until_written() {
        let gate = gate().with_pinned("diagnostic-provider", "cursor-account", "cursor-personal");
        assert!(gate.cursor_remote_reserve().is_ok());
        assert_eq!(gate.request_budget.attempts(), 1);
        assert_eq!(
            gate.outbound_attempt_count
                .load(std::sync::atomic::Ordering::Relaxed),
            0
        );
        assert!(gate.attempted_provider_ids.lock().is_empty());
        gate.cursor_remote_sent();
        assert_eq!(gate.request_budget.attempts(), 1);
        assert_eq!(
            gate.outbound_attempt_count
                .load(std::sync::atomic::Ordering::Relaxed),
            1
        );
        assert_eq!(
            &*gate.attempted_provider_ids.lock(),
            &["diagnostic-provider"]
        );
    }

    #[tokio::test]
    async fn diagnostic_html_failure_is_scored_once_and_releases_sticky() {
        let gate = gate();
        let result: Result<(), GatewayError> = gate
            .execute_observed(
                || async {
                    Err(crate::error::classify_upstream_error(
                        403,
                        "<html><title>系统终端 - 异常状态诊断</title></html>",
                        None,
                    ))
                },
                |_| {},
                &RetryPolicy::default(),
            )
            .await;
        let error = result.unwrap_err();
        assert_eq!(
            gate.request_budget.attempts(),
            1,
            "never retry the rejected credential"
        );
        let score = gate
            .smart_routing
            .score("diagnostic-provider", "fixture-model");
        assert!(
            (85.0..85.1).contains(&score),
            "expected exactly one -15 penalty: {score}"
        );
        assert_eq!(
            gate.smart_routing.score("other-provider", "fixture-model"),
            100.0
        );
        assert_eq!(
            gate.smart_routing
                .score("diagnostic-provider", "other-model"),
            100.0
        );
        gate.finish_error(&error);
        assert!(gate
            .smart_routing
            .sticky(Some("diagnostic-session"), "fixture-model")
            .is_none());
        assert!(
            (85.0..85.1).contains(
                &gate
                    .smart_routing
                    .score("diagnostic-provider", "fixture-model")
            ),
            "finishing failure must not deduct twice"
        );
    }

    #[test]
    fn request_side_errors_do_not_reduce_availability() {
        let gate = gate();
        for error in [
            GatewayError::bad_request("invalid parameters"),
            crate::error::classify_upstream_error(400, "maximum context length", None),
            GatewayError::content_filtered("policy violation"),
            GatewayError::bad_request("cancelled").with_code("attempt_cancelled"),
        ] {
            gate.observe_error(&error);
        }
        assert_eq!(
            gate.smart_routing
                .score("diagnostic-provider", "fixture-model"),
            100.0
        );
    }
}
