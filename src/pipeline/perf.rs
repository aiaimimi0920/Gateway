//! Isolated benchmark diagnostics. Disabled mode has no clock read, allocation,
//! payload inspection or metric update. Only fixed stage names leave the process.
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        OnceLock,
    },
    time::Instant,
};

#[derive(Clone, Copy)]
pub(crate) enum Stage {
    Auth,
    Quota,
    Audit,
    Permit,
    Send,
    Header,
    Content,
    Eof,
    Finalize,
    Decode,
    Route,
    BeforeSend,
    AuditBegin,
    AuditCommit,
    AuditPool,
    AuditLock,
    AuditTransaction,
    AuditInsert,
    AuditUpdateRoute,
    BalanceWrite,
}
const LABELS: [&str; 20] = [
    "auth",
    "quota_reserve",
    "audit_create_and_route",
    "admission_permit",
    "outbound_connect_send",
    "first_header",
    "first_content",
    "eof",
    "async_finalize",
    "native_json_decode",
    "route_select",
    "pipeline_to_send",
    "audit_finalize_pool_and_lock",
    "audit_finalize_commit",
    "audit_finalize_pool",
    "audit_finalize_begin_immediate",
    "audit_finalize_transaction",
    "audit_insert_sql",
    "audit_route_sql",
    "balance_write_transaction",
];

// Only one bin is updated per observation. Fold on scrape, never in the request path.
const LIMITS: &[u64] = &[
    10,
    25,
    50,
    100,
    200,
    300,
    500,
    750,
    1000,
    1500,
    2000,
    3000,
    4000,
    5000,
    6000,
    8000,
    10_000,
    12_000,
    16_000,
    20_000,
    25_000,
    32_000,
    40_000,
    50_000,
    64_000,
    80_000,
    100_000,
    125_000,
    160_000,
    200_000,
    250_000,
    500_000,
    1_000_000,
    2_000_000,
    5_000_000,
    10_000_000,
    30_000_000,
    60_000_000,
    120_000_000,
];
struct Histogram {
    bins: [AtomicU64; LIMITS.len() + 1],
    sum: AtomicU64,
}
impl Histogram {
    const fn new() -> Self {
        Self {
            bins: [const { AtomicU64::new(0) }; LIMITS.len() + 1],
            sum: AtomicU64::new(0),
        }
    }
    fn observe(&self, us: u64) {
        let index = LIMITS.partition_point(|&limit| limit < us);
        self.bins[index].fetch_add(1, Relaxed);
        self.sum.fetch_add(us, Relaxed);
    }
    fn render(&self, label: &str, out: &mut String) {
        use std::fmt::Write;
        let mut count = 0;
        for (limit, bin) in LIMITS.iter().zip(&self.bins) {
            count += bin.load(Relaxed);
            let _ = writeln!(
                out,
                "gateway_perf_stage_us_bucket{{stage=\"{label}\",le=\"{limit}\"}} {count}"
            );
        }
        count += self.bins[LIMITS.len()].load(Relaxed);
        let _ = writeln!(
            out,
            "gateway_perf_stage_us_bucket{{stage=\"{label}\",le=\"+Inf\"}} {count}"
        );
        let _ = writeln!(
            out,
            "gateway_perf_stage_us_count{{stage=\"{label}\"}} {count}"
        );
        let _ = writeln!(
            out,
            "gateway_perf_stage_us_sum{{stage=\"{label}\"}} {}",
            self.sum.load(Relaxed)
        );
    }
}
static DATA: [Histogram; LABELS.len()] = [const { Histogram::new() }; LABELS.len()];
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("GATEWAY_PERF_STAGE_TIMING").as_deref() == Ok("1"))
}
pub(crate) fn start() -> Option<Instant> {
    enabled().then(Instant::now)
}
pub(crate) fn record(stage: Stage, start: Instant) {
    if enabled() {
        DATA[stage as usize].observe(start.elapsed().as_micros() as u64);
    }
}
pub(crate) struct Span(Stage, Option<Instant>);
tokio::task_local! { pub(crate) static ORIGIN: Instant; }
/// Time until the HTTP response head, before polling the response body. The send span
/// includes a pooled connection checkout/handshake when applicable, not TCP time alone.
pub(crate) async fn receive<F, T, E>(pending: F) -> Result<T, E>
where
    F: std::future::Future<Output = Result<T, E>>,
{
    if !enabled() {
        return pending.await;
    }
    let _ = ORIGIN.try_with(|start| record(Stage::BeforeSend, *start));
    let timer = span(Stage::Send);
    let result = pending.await;
    drop(timer);
    if result.is_ok() {
        let _ = ORIGIN.try_with(|start| record(Stage::Header, *start));
    }
    result
}
pub(crate) fn span(stage: Stage) -> Span {
    Span(stage, start())
}
impl Drop for Span {
    fn drop(&mut self) {
        if let Some(t) = self.1 {
            record(self.0, t)
        }
    }
}
pub(crate) fn render(out: &mut String) {
    if !enabled() {
        return;
    }
    out.push_str("# TYPE gateway_perf_stage_us histogram\n");
    for (histogram, label) in DATA.iter().zip(LABELS) {
        histogram.render(label, out);
    }
}

pub(crate) fn has_content(event: &serde_json::Value) -> bool {
    let text = if event["type"] == "response.output_text.delta" {
        event.get("delta")
    } else {
        event.pointer("/choices/0/delta/content")
    };
    text.and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cumulative_bins_include_boundary_and_overflow() {
        let histogram = Histogram::new();
        for us in [0, 10, 11, 120_000_001] {
            histogram.observe(us);
        }
        let mut out = String::new();
        histogram.render("auth", &mut out);
        for suffix in [
            "le=\"10\"} 2",
            "le=\"25\"} 3",
            "le=\"+Inf\"} 4",
            "_count{stage=\"auth\"} 4",
            "_sum{stage=\"auth\"} 120000022",
        ] {
            assert!(out.lines().any(|line| line.ends_with(suffix)));
        }
    }

    #[test]
    fn control_and_tool_frames_are_not_first_text() {
        assert!(!has_content(
            &json!({"type":"response.function_call_arguments.delta", "delta":"{}"})
        ));
        assert!(!has_content(
            &json!({"type":"response.output_text.delta", "delta":""})
        ));
        assert!(has_content(
            &json!({"type":"response.output_text.delta", "delta":"ok"})
        ));
        assert!(has_content(
            &json!({"choices":[{"delta":{"content":"ok"}}]})
        ));
    }
}
