//! Merge already-complete counters into stream settlement when possible. Other
//! deliveries use one conditional patch. Never hold up billing for a body.
use super::{AppState, Report};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::Duration,
};
use tokio::sync::{oneshot, Semaphore};

static WRITES: Semaphore = Semaphore::const_new(256);
static LOST: AtomicU64 = AtomicU64::new(0);
static UNBOUND: AtomicU64 = AtomicU64::new(0);
static INCOMPLETE: AtomicU64 = AtomicU64::new(0);
static BYTES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

pub(crate) fn render(output: &mut String) {
    use std::fmt::Write;
    for (name, value) in [
        "client_request_wire",
        "client_request_decoded",
        "upstream_request_wire",
        "upstream_response_wire",
        "client_response_wire",
    ]
    .into_iter()
    .zip(&BYTES)
    {
        let _ = writeln!(output, "gateway_{name}_bytes_total {}", value.load(Relaxed));
    }
    for (name, counter) in [
        ("unbound", &UNBOUND),
        ("incomplete", &INCOMPLETE),
        ("write_failed", &LOST),
    ] {
        let _ = writeln!(
            output,
            "gateway_traffic_{name}_total {}",
            counter.load(Relaxed)
        );
    }
}

fn lost() {
    if LOST
        .fetch_add(1, Relaxed)
        .saturating_add(1)
        .is_power_of_two()
    {
        tracing::warn!("Network traffic audit write unavailable or saturated");
    }
}

// A stream's audit can run before or after its last downstream write. Only
// the last Meter may close the report. The audit never awaits this channel.
#[derive(Clone)]
pub(crate) struct Handoff(Arc<parking_lot::Mutex<Option<oneshot::Receiver<Pending>>>>);

impl std::fmt::Debug for Handoff {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Handoff")
    }
}

impl super::Meter {
    pub(crate) fn handoff(&self) -> Option<Handoff> {
        self.0.audit.get()?;
        let (sender, receiver) = oneshot::channel();
        self.0.terminal.set(sender).ok()?;
        Some(Handoff(Arc::new(parking_lot::Mutex::new(Some(receiver)))))
    }
}

pub(crate) struct Pending {
    state: Arc<AppState>,
    id: String,
    report: Option<Report>,
}

impl Handoff {
    pub(crate) fn merge(&self, id: &str, trace: &mut Option<serde_json::Value>) -> Option<Pending> {
        // Take and close even an empty receiver. If send races with try_recv,
        // either side dropping an uncommitted report schedules the same patch.
        let mut rx = self.0.lock().take()?;
        let pending = rx.try_recv().ok()?;
        if pending.id != id {
            return None;
        }
        let trace = trace.as_mut()?.as_object_mut()?;
        let value = serde_json::to_value(pending.report.as_ref()?).ok()?;
        trace.insert("networkTraffic".into(), value);
        Some(pending)
    }
}

impl Pending {
    pub(crate) fn committed(mut self) {
        self.report = None;
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        // Also covers a lost terminal race, cancellation and database errors.
        if let Some(report) = self.report.take() {
            schedule(&self.state, std::mem::take(&mut self.id), report);
        }
    }
}

pub(super) fn record(
    state: &Arc<AppState>,
    id: Option<String>,
    report: Report,
    terminal: Option<oneshot::Sender<Pending>>,
) {
    for (value, counter) in [
        report.client_request_wire_bytes,
        report.client_request_decoded_bytes,
        report.upstream_request_wire_bytes,
        report.upstream_response_wire_bytes,
        report.client_response_wire_bytes,
    ]
    .into_iter()
    .zip(&BYTES)
    {
        counter.fetch_add(value, Relaxed);
    }
    if report.incomplete {
        INCOMPLETE.fetch_add(1, Relaxed);
    }
    let Some(id) = id else {
        // Rejections before authentication have no durable identity.
        UNBOUND.fetch_add(1, Relaxed);
        return;
    };
    if let Some(tx) = terminal {
        let _ = tx.send(Pending {
            state: state.clone(),
            id,
            report: Some(report),
        });
    } else {
        schedule(state, id, report);
    }
}

fn schedule(state: &Arc<AppState>, id: String, report: Report) {
    let (Ok(runtime), Ok(slot)) = (tokio::runtime::Handle::try_current(), WRITES.try_acquire())
    else {
        return lost();
    };
    let state = state.clone();
    let drain = state.track_audit_finalizer();
    runtime.spawn(async move {
        let _slot = slot;
        let _drain = drain;
        let Ok(value) = serde_json::to_value(report) else {
            return lost();
        };
        // Only retry the same conditional patch, never the model operation.
        for _ in 0..2 {
            if matches!(
                tokio::time::timeout(Duration::from_secs(5), patch(&state, &id, &value)).await,
                Ok(Ok(()))
            ) {
                return;
            }
        }
        lost();
    });
}

async fn patch(state: &AppState, id: &str, value: &serde_json::Value) -> Result<(), sqlx::Error> {
    // Both finalizers preserve this subtree if stream completion wins the race
    // in the opposite order. The existing row owns retention and authorization.
    if let Some(local) = &state.local_runtime {
        let changed = sqlx::query("UPDATE request_audits SET payload = json_set(payload, '$.routeTrace',
            json_set(CASE WHEN json_type(payload,'$.routeTrace')='object'
                THEN json_extract(payload,'$.routeTrace') ELSE '{}' END, '$.networkTraffic', json(?)))
            WHERE id=? AND json_type(payload,'$.routeTrace.networkTraffic') IS NULL")
            .bind(value.to_string()).bind(id).execute(&local.pool).await?;
        if changed.rows_affected() == 0 {
            sqlx::query(
                "SELECT 1 FROM request_audits WHERE id=? AND
                         json_type(payload,'$.routeTrace.networkTraffic')='object'",
            )
            .bind(id)
            .fetch_one(&local.pool)
            .await?;
        }
    } else if let Some(pool) = &state.pg_pool {
        let changed = sqlx::query("UPDATE gateway_request_audits
            SET route_trace = coalesce(route_trace, '{}'::jsonb) || jsonb_build_object('networkTraffic', $2::jsonb)
            WHERE id=$1 AND route_trace->'networkTraffic' IS NULL")
            .bind(id).bind(sqlx::types::Json(value)).execute(pool).await?;
        if changed.rows_affected() == 0 {
            sqlx::query(
                "SELECT 1 FROM gateway_request_audits WHERE id=$1
                         AND jsonb_typeof(route_trace->'networkTraffic')='object'",
            )
            .bind(id)
            .fetch_one(pool)
            .await?;
        }
    } else {
        return Err(sqlx::Error::RowNotFound);
    }
    Ok(())
}
