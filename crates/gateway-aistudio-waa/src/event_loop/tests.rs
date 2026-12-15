use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::{set_after_task, set_cleanup, EventLoop, Pending};

const STACK: usize = 1 << 20;
const WAIT: Duration = Duration::from_secs(5);

fn recorder() -> (
    Arc<Mutex<Vec<String>>>,
    impl Fn(&str) -> Box<dyn FnOnce() + Send>,
) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    let make = move |label: &str| {
        let (sink, label) = (sink.clone(), label.to_string());
        Box::new(move || sink.lock().unwrap().push(label)) as Box<dyn FnOnce() + Send>
    };
    (log, make)
}

fn drain(event_loop: &EventLoop) {
    let (done, wait) = mpsc::channel();
    assert!(event_loop.post(Box::new(move || done.send(()).unwrap())));
    wait.recv_timeout(WAIT).unwrap();
}

#[test]
fn jobs_run_in_post_order_on_one_thread() {
    let event_loop = EventLoop::spawn("waa-test", STACK).unwrap();
    let threads = Arc::new(Mutex::new(Vec::new()));
    for index in 0..20 {
        let threads = threads.clone();
        event_loop.post(Box::new(move || {
            threads
                .lock()
                .unwrap()
                .push((index, thread::current().id()))
        }));
    }
    drain(&event_loop);
    let seen = threads.lock().unwrap().clone();
    assert_eq!(
        seen.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
        (0..20).collect::<Vec<_>>()
    );
    assert!(seen.iter().all(|(_, id)| *id == seen[0].1));
    assert_ne!(seen[0].1, thread::current().id());
    event_loop.close();
}

#[test]
fn timers_fire_in_deadline_order_after_their_delay() {
    let event_loop = EventLoop::spawn("waa-test", STACK).unwrap();
    let (log, job) = recorder();
    let started = Instant::now();
    event_loop.schedule(Duration::from_millis(60), job("late"));
    event_loop.schedule(Duration::from_millis(20), job("early"));
    event_loop.schedule(Duration::ZERO, job("now"));
    let (done, wait) = mpsc::channel();
    event_loop.schedule(
        Duration::from_millis(80),
        Box::new(move || done.send(started.elapsed()).unwrap()),
    );
    let elapsed = wait.recv_timeout(WAIT).unwrap();
    assert!(elapsed >= Duration::from_millis(80));
    assert_eq!(*log.lock().unwrap(), ["now", "early", "late"]);
    event_loop.close();
}

#[test]
fn due_timer_precedes_a_later_post_while_a_job_is_running() {
    let event_loop = EventLoop::spawn("waa-test", STACK).unwrap();
    let (log, job) = recorder();
    event_loop.post(Box::new(|| thread::sleep(Duration::from_millis(60))));
    event_loop.schedule(Duration::from_millis(10), job("timer"));
    thread::sleep(Duration::from_millis(30));
    event_loop.post(job("post"));
    drain(&event_loop);
    assert_eq!(*log.lock().unwrap(), ["timer", "post"]);
    event_loop.close();
}

#[test]
fn after_task_runs_after_every_job_and_cleanup_on_close() {
    let event_loop = EventLoop::spawn("waa-test", STACK).unwrap();
    let (log, job) = recorder();
    let hooks_log = log.clone();
    let (checkpoint, completed) = mpsc::channel();
    assert!(event_loop.post(Box::new(move || {
        let after_log = hooks_log.clone();
        set_after_task(move || {
            after_log.lock().unwrap().push("after".into());
            checkpoint.send(()).unwrap();
        });
        set_cleanup(move || hooks_log.lock().unwrap().push("cleanup".into()));
    })));
    assert!(event_loop.post(job("a")));
    assert!(event_loop.post(job("b")));
    // drain() signals from inside a job. Closing then could legitimately
    // cancel its checkpoint. Wait for the hooks of setup, a and b instead.
    for _ in 0..3 {
        completed.recv_timeout(WAIT).unwrap();
    }
    event_loop.close();
    assert!(event_loop.wait_exited(WAIT));
    let seen = log.lock().unwrap().clone();
    assert_eq!(seen, ["after", "a", "after", "b", "after", "cleanup"]);
}

#[test]
fn closing_during_a_job_skips_its_checkpoint_but_runs_cleanup() {
    let event_loop = EventLoop::spawn("waa-test", STACK).unwrap();
    let (log, job) = recorder();
    let closing = event_loop.clone();
    let after_log = log.clone();
    let cleanup = job("cleanup");
    assert!(event_loop.post(Box::new(move || {
        set_after_task(move || after_log.lock().unwrap().push("after".into()));
        set_cleanup(cleanup);
        closing.close();
    })));
    assert!(event_loop.wait_exited(WAIT));
    assert_eq!(*log.lock().unwrap(), ["cleanup"]);
}

#[test]
fn closed_loop_rejects_posts_and_drops_timers() {
    let event_loop = EventLoop::spawn("waa-test", STACK).unwrap();
    let (log, job) = recorder();
    event_loop.schedule(Duration::from_millis(20), job("timer"));
    event_loop.close();
    assert!(!event_loop.post(job("post")));
    assert!(event_loop.wait_exited(WAIT));
    thread::sleep(Duration::from_millis(40));
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn panicking_job_stops_the_loop_and_runs_cleanup() {
    let event_loop = EventLoop::spawn("waa-test", STACK).unwrap();
    let (done, wait) = mpsc::channel::<()>();
    event_loop.post(Box::new(move || {
        set_cleanup(move || done.send(()).unwrap())
    }));
    event_loop.post(Box::new(|| panic!("job failure")));
    wait.recv_timeout(WAIT).unwrap();
    assert!(event_loop.wait_exited(WAIT));
    assert!(!event_loop.post(Box::new(|| {})));
}

#[test]
fn pending_waits_for_outstanding_loads_until_deadline() {
    let pending = Arc::new(Pending::default());
    assert!(pending.wait_until(Instant::now()));
    pending.add();
    assert!(!pending.wait_until(Instant::now() + Duration::from_millis(20)));
    let worker = pending.clone();
    let handle = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        worker.done();
    });
    assert!(pending.wait_until(Instant::now() + WAIT));
    handle.join().unwrap();
}
