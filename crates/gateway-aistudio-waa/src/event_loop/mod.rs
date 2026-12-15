//! Ordered task queue on one dedicated OS thread (port of upstream `loop.go`).
//!
//! Jobs and due timers run serially in arrival order. After every job the
//! thread-local `after_task` hook runs (microtask checkpoint / kept-object
//! clearing in the runtime) and `cleanup` runs once on the same thread when
//! the loop ends. Hooks are installed from inside a job because the state they
//! touch (the JS context) never leaves the loop thread.

use std::cell::RefCell;
use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, VecDeque};
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

mod pending;
#[cfg(test)]
mod tests;

pub use pending::Pending;

/// Work item executed on the loop thread.
pub type Job = Box<dyn FnOnce() + Send + 'static>;

struct Timer {
    due: Instant,
    seq: u64,
    job: Job,
}

impl PartialEq for Timer {
    fn eq(&self, other: &Self) -> bool {
        (self.due, self.seq) == (other.due, other.seq)
    }
}

impl Eq for Timer {}

impl PartialOrd for Timer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Timer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.due, self.seq).cmp(&(other.due, other.seq))
    }
}

#[derive(Default)]
struct State {
    queue: VecDeque<Job>,
    timers: BinaryHeap<Reverse<Timer>>,
    next_seq: u64,
    closed: bool,
    exited: bool,
}

impl State {
    /// Moves due timers into the queue in deadline order. Called before every
    /// enqueue and dequeue so a timer that fired before a later `post` keeps
    /// its place ahead of it, as Go's `time.AfterFunc` + `post` would.
    fn promote_due(&mut self, now: Instant) {
        while self
            .timers
            .peek()
            .is_some_and(|Reverse(timer)| timer.due <= now)
        {
            if let Some(Reverse(timer)) = self.timers.pop() {
                self.queue.push_back(timer.job);
            }
        }
    }
}

#[derive(Default)]
struct Hooks {
    after_task: Option<Rc<dyn Fn()>>,
    cleanup: Option<Box<dyn FnOnce()>>,
}

thread_local! {
    static HOOKS: RefCell<Hooks> = RefCell::new(Hooks::default());
}

/// Installs the hook run after every task; call from a job on the loop thread.
pub fn set_after_task(hook: impl Fn() + 'static) {
    HOOKS.with(|hooks| hooks.borrow_mut().after_task = Some(Rc::new(hook)));
}

/// Installs the hook run when the loop ends; call from a job on the loop thread.
pub fn set_cleanup(hook: impl FnOnce() + 'static) {
    HOOKS.with(|hooks| hooks.borrow_mut().cleanup = Some(Box::new(hook)));
}

/// Handle shared by the loop thread and its producers.
pub struct EventLoop {
    state: Mutex<State>,
    wake: Condvar,
    exited: Condvar,
}

impl EventLoop {
    /// Starts the loop thread with the given stack reservation.
    pub fn spawn(name: &str, stack_size: usize) -> std::io::Result<Arc<EventLoop>> {
        let event_loop = Arc::new(EventLoop {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
            exited: Condvar::new(),
        });
        let worker = event_loop.clone();
        thread::Builder::new()
            .name(name.into())
            .stack_size(stack_size)
            .spawn(move || worker.run())?;
        Ok(event_loop)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn run(&self) {
        // Runs cleanup and signals exit even if a job panics.
        struct Exit<'a>(&'a EventLoop);
        impl Drop for Exit<'_> {
            fn drop(&mut self) {
                let cleanup = HOOKS.with(|hooks| std::mem::take(&mut *hooks.borrow_mut()));
                if let Some(cleanup) = cleanup.cleanup {
                    let _ = panic::catch_unwind(AssertUnwindSafe(cleanup));
                }
                let mut state = self.0.lock();
                state.closed = true;
                state.exited = true;
                state.queue.clear();
                state.timers.clear();
                drop(state);
                self.0.exited.notify_all();
            }
        }
        let _exit = Exit(self);
        while let Some(job) = self.next_job() {
            if panic::catch_unwind(AssertUnwindSafe(job)).is_err() {
                return;
            }
            if self.is_closed() {
                return;
            }
            let after = HOOKS.with(|hooks| hooks.borrow().after_task.clone());
            if let Some(after) = after {
                if panic::catch_unwind(AssertUnwindSafe(|| after())).is_err() {
                    return;
                }
            }
        }
    }

    pub fn is_closed(&self) -> bool {
        self.lock().closed
    }

    fn next_job(&self) -> Option<Job> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            let now = Instant::now();
            state.promote_due(now);
            if let Some(job) = state.queue.pop_front() {
                return Some(job);
            }
            let next_due = state.timers.peek().map(|Reverse(timer)| timer.due);
            state = match next_due {
                Some(due) => {
                    self.wake
                        .wait_timeout(state, due.saturating_duration_since(now))
                        .unwrap_or_else(|p| p.into_inner())
                        .0
                }
                None => self
                    .wake
                    .wait(state)
                    .unwrap_or_else(|poison| poison.into_inner()),
            };
        }
    }

    /// Appends a job; returns false once the loop is closed.
    pub fn post(&self, job: Job) -> bool {
        let mut state = self.lock();
        if state.closed {
            return false;
        }
        state.promote_due(Instant::now());
        state.queue.push_back(job);
        drop(state);
        self.wake.notify_one();
        true
    }

    /// Appends a job after `delay`; non-positive delays post immediately.
    pub fn schedule(&self, delay: Duration, job: Job) {
        if delay.is_zero() {
            self.post(job);
            return;
        }
        let mut state = self.lock();
        if state.closed {
            return;
        }
        let seq = state.next_seq;
        state.next_seq += 1;
        state.timers.push(Reverse(Timer {
            due: Instant::now() + delay,
            seq,
            job,
        }));
        drop(state);
        self.wake.notify_one();
    }

    /// Stops the loop, dropping queued jobs and pending timers.
    pub fn close(&self) {
        let mut state = self.lock();
        if state.closed {
            return;
        }
        state.closed = true;
        let queue = std::mem::take(&mut state.queue);
        let timers = std::mem::take(&mut state.timers);
        drop(state);
        // Dropped outside the lock: jobs may own channels whose receivers wake up.
        drop((queue, timers));
        self.wake.notify_all();
    }

    /// Waits until the loop thread has run its cleanup; false on timeout.
    pub fn wait_exited(&self, timeout: Duration) -> bool {
        let state = self.lock();
        let (state, _) = self
            .exited
            .wait_timeout_while(state, timeout, |state| !state.exited)
            .unwrap_or_else(|poison| poison.into_inner());
        state.exited
    }
}
