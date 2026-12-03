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
}
const LABELS: [&str; 9] = [
    "auth",
    "quota_reserve",
    "audit_create_and_route",
    "admission_permit",
    "outbound_connect_send",
    "first_header",
    "first_content",
    "eof",
    "async_finalize",
];
static DATA: [(AtomicU64, AtomicU64); 9] = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; 9];
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("GATEWAY_PERF_STAGE_TIMING").as_deref() == Ok("1"))
}
pub(crate) fn start() -> Option<Instant> {
    enabled().then(Instant::now)
}
pub(crate) fn record(stage: Stage, start: Instant) {
    if enabled() {
        let (count, total) = &DATA[stage as usize];
        total.fetch_add(start.elapsed().as_micros() as u64, Relaxed);
        count.fetch_add(1, Relaxed);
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
    use std::fmt::Write;
    if !enabled() {
        return;
    }
    for (i, label) in LABELS.iter().enumerate() {
        let (count, total) = &DATA[i];
        let _=writeln!(out,"gateway_perf_stage_us_count{{stage=\"{label}\"}} {}\ngateway_perf_stage_us_sum{{stage=\"{label}\"}} {}",count.load(Relaxed),total.load(Relaxed));
    }
}
