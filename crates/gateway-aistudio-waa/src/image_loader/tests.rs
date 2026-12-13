use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use super::*;

const WAIT: Duration = Duration::from_secs(5);

fn vm() -> (Arc<EventLoop>, Arc<Pending>) {
    (
        EventLoop::spawn("waa-image-test", 1 << 20).unwrap(),
        Arc::new(Pending::default()),
    )
}

#[test]
fn settle_waits_for_dispatch_and_nested_loads() {
    let (event_loop, pending) = vm();
    let deadline = Instant::now() + WAIT;
    let loader = ImageLoader::new(deadline);
    let (resume, gate) = mpsc::channel();
    event_loop.post(Box::new(move || gate.recv_timeout(WAIT).unwrap()));
    let (done, result) = mpsc::channel();
    let nested = loader.clone();
    let nested_loop = event_loop.clone();
    let nested_pending = pending.clone();
    loader
        .submit("probe".into(), &pending, &event_loop, move |loaded| {
            assert!(loaded);
            assert!(!nested_pending.wait_until(Instant::now()));
            nested
                .submit(String::new(), &nested_pending, &nested_loop, move |ok| {
                    done.send(ok).unwrap()
                })
                .unwrap();
        })
        .unwrap();
    let job = loader.lock().jobs.pop_front().unwrap();
    (job.finish)(true);
    // The VM is blocked: posting the callback alone cannot release pending.
    assert!(!pending.wait_until(Instant::now()));
    resume.send(()).unwrap();
    assert!(pending.wait_until(deadline));
    assert!(!result.try_recv().unwrap());
    event_loop.close();
}

#[test]
fn fixed_workers_bound_parallelism_and_close_cancels_the_backlog() {
    let (event_loop, pending) = vm();
    let (started, observed) = mpsc::channel();
    let (resume, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let probe = |_: &str| {
        started.send(thread::current().id()).unwrap();
        let _ = gate.lock().unwrap().recv_timeout(WAIT);
        true
    };
    let (completed, results) = mpsc::channel();
    let deadline = Instant::now() + WAIT;
    with_pool(deadline, &probe, |loader| {
        let submit = || {
            let completed = completed.clone();
            loader
                .submit("probe".into(), &pending, &event_loop, move |ok| {
                    completed.send(ok).unwrap();
                })
                .unwrap();
        };
        let mut threads = std::collections::HashSet::new();
        for _ in 0..WORKERS {
            submit();
            threads.insert(observed.recv_timeout(WAIT).unwrap());
        }
        assert_eq!(threads.len(), WORKERS);
        for _ in 0..QUEUE_LIMIT {
            submit();
        }
        assert_eq!(loader.lock().jobs.len(), QUEUE_LIMIT);
        submit();
        assert!(!results.recv_timeout(WAIT).unwrap());
        loader.close();
        assert!(loader.lock().jobs.is_empty());
        drop(resume);
        Ok(())
    })
    .unwrap();
    assert!(pending.wait_until(deadline));
    assert!(results.try_recv().is_err());
    assert!(observed.try_recv().is_err());
    event_loop.close();
}

#[test]
fn invalid_urls_consume_the_shared_budget_even_if_the_vm_catches_the_error() {
    let (event_loop, pending) = vm();
    let failures = Arc::new(AtomicUsize::new(0));
    let deadline = Instant::now() + WAIT;
    let outcome = with_pool(deadline, &|_| panic!("invalid URL reached I/O"), |loader| {
        let frame = loader.clone();
        for i in 0..REGISTRATION_LIMIT {
            let failures = failures.clone();
            let origin = if i % 2 == 0 { &loader } else { &frame };
            origin
                .submit(
                    "x".repeat(MAX_IMAGE_URL_LEN + 1),
                    &pending,
                    &event_loop,
                    move |ok| {
                        assert!(!ok);
                        failures.fetch_add(1, Ordering::SeqCst);
                    },
                )
                .unwrap();
        }
        assert!(frame
            .submit("probe".into(), &pending, &event_loop, |_| {})
            .is_err());
        assert!(pending.wait_until(deadline));
        Ok(())
    });
    assert!(matches!(outcome, Err(VmError::Failed(msg)) if msg == EXHAUSTED));
    assert_eq!(failures.load(Ordering::SeqCst), REGISTRATION_LIMIT);
    event_loop.close();
}

#[test]
fn expired_or_closed_vm_drops_pending_without_io_or_dispatch() {
    let (event_loop, pending) = vm();
    event_loop.close();
    let loader = ImageLoader::new(Instant::now());
    loader
        .submit("probe".into(), &pending, &event_loop, |_| {
            panic!("closed VM")
        })
        .unwrap();
    assert!(loader.lock().jobs.is_empty());
    assert!(pending.wait_until(Instant::now()));
    loader.close();
    assert!(loader
        .submit("probe".into(), &pending, &event_loop, |_| {})
        .is_err());
    assert!(pending.wait_until(Instant::now()));
}
