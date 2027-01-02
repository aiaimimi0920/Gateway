//! Body counters for one public inference request or one serial Responses create.
//! Keep the owner alive through admission, response polling and cancellation. A
//! task-local alone would miss detached admission and all post-handoff SSE data.
use crate::state::AppState;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

mod body;
pub(crate) mod native;
pub(crate) mod profiled;
mod store;
pub(crate) mod websocket;
pub(crate) use body::observe;
pub(crate) use store::{render, Handoff};

tokio::task_local! { static ACTIVE: Meter; }

#[derive(Clone)]
pub(crate) struct Meter(Arc<Owner>);

struct Owner {
    state: Arc<AppState>,
    audit: OnceLock<String>,
    terminal: OnceLock<tokio::sync::oneshot::Sender<store::Pending>>,
    report: Mutex<Report>,
    // Keep an active PG turn visible through handoff to its final write, even
    // when an upgraded connection outlives axum's HTTP graceful drain.
    _pending: Option<crate::local_runtime::FinalizerGuard>,
}

// Bound both the record count and label sizes independently of operator retry
// settings. Overflow still counts bytes, without claiming a particular route.
const MAX_HOPS: usize = 32;

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    version: u8,
    compact: bool,
    transport: String,
    request_encoding: String,
    client_request_wire_bytes: u64,
    client_request_decoded_bytes: u64,
    client_response_wire_bytes: u64,
    client_status: Option<u16>,
    termination: String,
    upstream_attempts: u64,
    upstream_request_wire_bytes: u64,
    upstream_request_decoded_bytes: u64,
    upstream_response_wire_bytes: u64,
    incremental: bool,
    automatic: bool,
    incomplete: bool,
    attempts: Vec<Hop>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hop {
    count: u64,
    zstd: u64,
    provider: String,
    model: String,
    transport: String,
    request_encoding: String,
    request_wire_bytes: u64,
    request_decoded_bytes: u64,
    response_wire_bytes: u64,
    response_observed_bytes: u64,
    response_encoding: String,
    status: Option<u16>,
    compression_us: u64,
    incremental: bool,
    automatic: bool,
    incomplete: bool,
}

impl Report {
    fn push_hop(&mut self, provider: String, model: String) {
        self.upstream_attempts += 1;
        if self.attempts.len() < MAX_HOPS {
            self.attempts.push(Hop {
                count: 1,
                provider,
                model,
                ..Hop::default()
            });
            return;
        }
        // Keep exact multiplicity and totals after the per-route detail cap.
        // Clearing transport marks this admission pending until begin().
        if self.attempts.len() == MAX_HOPS {
            self.attempts.push(Hop {
                provider: "other".into(),
                model: "other".into(),
                incomplete: true,
                ..Hop::default()
            });
        }
        let overflow = &mut self.attempts[MAX_HOPS];
        overflow.count += 1;
        overflow.transport.clear();
    }
}

fn label(value: &str) -> String {
    // Route and model identifiers are the only high-cardinality labels in the
    // report. Reject URL parameters, credential shapes and free-form headers.
    if value.is_empty()
        || value.len() > 160
        || value
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("sk-"))
        || value.contains("://")
        || !value
            .chars()
            .all(|c| c.is_alphanumeric() || "_-./:+".contains(c))
    {
        return "unknown".into();
    }
    value.to_owned()
}

pub(crate) fn current() -> Option<Meter> {
    ACTIVE.try_with(Clone::clone).ok()
}

impl Meter {
    fn new(state: &Arc<AppState>, transport: &str) -> Self {
        Self(Arc::new(Owner {
            state: state.clone(),
            audit: OnceLock::new(),
            terminal: OnceLock::new(),
            _pending: state
                .pg_pool
                .as_ref()
                .map(|_| state.lifecycle.pg_audit_finalizers.track()),
            report: Mutex::new(Report {
                version: 1,
                transport: transport.into(),
                request_encoding: "identity".into(),
                termination: "pending".into(),
                ..Report::default()
            }),
        }))
    }

    pub(crate) fn bind(&self, id: &str) {
        // A nested tool call cannot replace the original public request.
        self.0.audit.get_or_init(|| id.to_owned());
    }

    pub(crate) fn websocket(state: &Arc<AppState>, bytes: usize) -> Self {
        let meter = Self::new(state, "ws");
        meter.0.report.lock().client_status = Some(101);
        meter.received(bytes);
        meter
    }

    pub(crate) fn ws_error(&self, status: u16) {
        self.0.report.lock().client_status = Some(status);
        self.finish("failed");
    }

    pub(crate) fn scope<F: std::future::Future>(
        &self,
        future: F,
    ) -> impl std::future::Future<Output = F::Output> {
        ACTIVE.scope(self.clone(), future)
    }

    pub(crate) fn stream_failed(&self, interrupted: bool) {
        let mut r = self.0.report.lock();
        r.termination = if interrupted {
            "interrupted"
        } else {
            "cancelled"
        }
        .into();
    }

    fn received(&self, len: usize) {
        let mut r = self.0.report.lock();
        r.client_request_wire_bytes += len as u64;
        if r.request_encoding == "identity" {
            r.client_request_decoded_bytes += len as u64;
        }
    }

    pub(crate) fn decoded(&self, len: usize) {
        let mut r = self.0.report.lock();
        r.request_encoding = "zstd".into();
        r.client_request_decoded_bytes = len as u64;
    }

    pub(crate) fn delivered(&self, len: usize) {
        self.0.report.lock().client_response_wire_bytes += len as u64;
    }

    pub(crate) fn finish(&self, end: &str) {
        let mut r = self.0.report.lock();
        if r.termination == "pending" || end == "interrupted" {
            r.termination = end.into();
        }
    }

    pub(crate) fn admitted(&self, provider: &str, model: &str) {
        self.0.report.lock().push_hop(label(provider), label(model));
    }
}

/// Bound to the current send before handing a body to a different task.
#[derive(Clone)]
pub(crate) struct Attempt {
    meter: Meter,
    index: usize,
}

impl Attempt {
    pub(crate) fn begin(transport: &str) -> Option<Self> {
        let meter = current()?;
        let mut r = meter.0.report.lock();
        if r.attempts.last().is_none_or(|a| !a.transport.is_empty()) {
            let (provider, model) = r
                .attempts
                .last()
                .map(|a| (a.provider.clone(), a.model.clone()))
                .unwrap_or_else(|| ("unknown".into(), "unknown".into()));
            r.push_hop(provider, model);
        }
        let index = r.attempts.len() - 1;
        let a = &mut r.attempts[index];
        a.transport = transport.into();
        a.request_encoding = "identity".into();
        a.response_encoding = "identity".into();
        drop(r);
        Some(Self { meter, index })
    }

    fn update(&self, change: impl FnOnce(&mut Hop)) {
        change(&mut self.meter.0.report.lock().attempts[self.index]);
    }

    pub(crate) fn request(
        &self,
        wire: u64,
        decoded: u64,
        encoding: &str,
        incremental: bool,
        micros: u64,
    ) {
        self.update(|a| {
            a.request_wire_bytes += wire;
            a.request_decoded_bytes += decoded;
            a.request_encoding = encoding.into();
            a.zstd += u64::from(encoding == "zstd" && wire > 0);
            a.compression_us += micros;
            a.incremental |= incremental;
        });
    }

    pub(crate) fn response(&self, len: usize) {
        self.update(|a| {
            a.response_observed_bytes += len as u64;
            a.response_wire_bytes += len as u64;
        });
    }

    pub(crate) fn status(&self, status: u16, encoding: &str, sse: bool) {
        self.update(|a| {
            a.status = Some(status);
            a.response_encoding = encoding.into();
            if sse {
                a.transport = "sse".into();
            }
        });
    }

    pub(crate) fn incomplete(&self) {
        self.update(|a| a.incomplete = true);
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let r = self.report.get_mut();
        if r.termination == "pending" {
            r.termination = "cancelled".into();
        }
        for a in &mut r.attempts {
            if a.count > 1 {
                a.transport = "mixed".into();
                a.request_encoding = "mixed".into();
                a.response_encoding = "mixed".into();
                a.status = None;
            } else if a.transport.is_empty() {
                a.transport = "unknown".into();
                a.incomplete = true;
            }
            if a.status.is_none() && a.request_wire_bytes > 0 {
                a.incomplete = true;
            }
            r.upstream_request_wire_bytes += a.request_wire_bytes;
            r.upstream_request_decoded_bytes += a.request_decoded_bytes;
            r.upstream_response_wire_bytes += a.response_wire_bytes;
            r.incremental |= a.incremental;
            r.automatic |= a.automatic;
            r.incomplete |= a.incomplete;
        }
        store::record(
            &self.state,
            self.audit.take(),
            std::mem::take(r),
            self.terminal.take(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_frames_bound_route_detail_without_losing_attempts() {
        let mut r = Report::default();
        for i in 0..123 {
            r.push_hop(format!("test{i}"), "model".into());
        }
        assert_eq!(r.attempts.len(), MAX_HOPS + 1);
        assert_eq!(r.upstream_attempts, 123);
        assert_eq!(r.attempts.iter().map(|hop| hop.count).sum::<u64>(), 123);
        assert!(r.attempts[MAX_HOPS].incomplete);
        assert_eq!(r.attempts[MAX_HOPS].provider, "other");
        for input in [
            "service?a=1",
            "account@host",
            "a\n",
            "",
            "sk-test",
            "Bearer fixture",
            "token=abc",
            "https://service.test/secret",
        ] {
            assert_eq!(label(input), "unknown");
        }
        assert_eq!(label("vendor/family_2.0:fast"), "vendor/family_2.0:fast");
    }
}
