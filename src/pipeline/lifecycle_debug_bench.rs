use super::*;
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{ProcessStatus::*, Threading::*},
};

fn counters() -> (u64, u64, usize) {
    let mut io = IO_COUNTERS::default();
    let mut mem = PROCESS_MEMORY_COUNTERS::default();
    let [mut creation, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    let time = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
    // SAFETY: current-process pseudo handle and writable, correctly sized outputs.
    unsafe {
        let p = GetCurrentProcess();
        assert_ne!(
            GetProcessTimes(p, &mut creation, &mut end, &mut kernel, &mut user),
            0
        );
        assert_ne!(GetProcessIoCounters(p, &mut io), 0);
        assert_ne!(
            GetProcessMemoryInfo(
                p,
                &mut mem,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32
            ),
            0
        );
    }
    (
        time(kernel) + time(user),
        io.WriteTransferCount,
        mem.WorkingSetSize,
    )
}
#[test]
#[ignore = "run alone with --nocapture for local measurements"]
fn debug_audit_benchmark() {
    run(measure);
}
async fn measure() {
    let lab = Lab::new().await;
    let body =
        json!({"model":"synthetic-model","input":"a".repeat(16384),"stream":true}).to_string();
    for _ in 0..4 {
        lab.request(&body).await;
    }
    let enabled = std::env::var("DEBUG_AUDIT_BENCH").as_deref() == Ok("on");
    lab.enabled(enabled).await;
    let db = std::path::PathBuf::from(lab.drain().await["directory"].as_str().unwrap())
        .join("audit.sqlite3");
    let start_bytes = db.metadata().unwrap().len();
    let first = counters();
    let mut peak = first.2;
    let mut times = vec![];
    let started = Instant::now();
    for _ in 0..80 {
        let (ttft, _) = lab.request(&body).await;
        assert!(ttft > 0);
        times.push(ttft);
        lab.sent.lock().unwrap().clear();
        peak = peak.max(counters().2);
    }
    let elapsed = started.elapsed();
    let status = lab.drain().await;
    let last = counters();
    times.sort();
    assert_eq!(status["count"], if enabled { 80 } else { 0 }, "{status}");
    let growth = db.metadata().unwrap().len() - start_bytes;
    println!("BENCH enabled={enabled} cpu_ms={} peak_rss={} write_bytes={} db_growth={growth} retained={} ttft_us_p50={} p95={} req_s={:.2} drain_ms={}",
        (last.0-first.0)/10000, peak, last.1-first.1, status["bytes"], times[39], times[75],
        80./elapsed.as_secs_f64(), (started.elapsed()-elapsed).as_millis());
    lab.finish().await;
}
