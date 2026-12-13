//! Per-proof resource limits shared by the top document and every frame.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Instant;

use crate::event_loop::{EventLoop, Pending};
use crate::mozjs::JsError;
use crate::runtime::VmError;

#[cfg(test)]
mod tests;

const WORKERS: usize = 4;
const QUEUE_LIMIT: usize = 16;
const REGISTRATION_LIMIT: usize = 64;
const MAX_IMAGE_URL_LEN: usize = 16384;
const EXHAUSTED: &str = "WAA 图片请求超过单次预算";

struct Job {
    address: String,
    finish: Box<dyn FnOnce(bool) + Send>,
}

struct PendingGuard(Arc<Pending>);

impl Drop for PendingGuard {
    fn drop(&mut self) {
        self.0.done();
    }
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    registrations: usize,
    exhausted: bool,
    closed: bool,
}

struct Pool {
    deadline: Instant,
    state: Mutex<State>,
    wake: Condvar,
}

#[derive(Clone)]
pub(crate) struct ImageLoader(Arc<Pool>);

impl ImageLoader {
    fn new(deadline: Instant) -> Self {
        Self(Arc::new(Pool {
            deadline,
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn submit(
        &self,
        address: String,
        pending: &Arc<Pending>,
        event_loop: &Arc<EventLoop>,
        dispatch: impl FnOnce(bool) + Send + 'static,
    ) -> Result<(), JsError> {
        let mut state = self.lock();
        if state.closed {
            return Err(JsError::msg("WAA 图片加载器已关闭"));
        }
        // Even a rejected URL consumes a registration: otherwise a busy VM
        // could grow the event loop without bound with error callbacks alone.
        if state.registrations == REGISTRATION_LIMIT {
            state.exhausted = true;
            return Err(JsError::msg(EXHAUSTED));
        }
        state.registrations += 1;
        pending.add();
        let guard = PendingGuard(pending.clone());
        let event_loop = event_loop.clone();
        let finish = move |loaded| {
            // Settle must observe nested loads issued by dispatch. A rejected
            // post or a cancelled job drops the same guard without invoking JS.
            event_loop.post(Box::new(move || {
                let _guard = guard;
                dispatch(loaded);
            }));
        };
        if !(1..=MAX_IMAGE_URL_LEN).contains(&address.len())
            || state.jobs.len() >= QUEUE_LIMIT
            || Instant::now() >= self.0.deadline
        {
            drop(state);
            finish(false);
        } else {
            state.jobs.push_back(Job {
                address,
                finish: Box::new(finish),
            });
            drop(state);
            self.0.wake.notify_one();
        }
        Ok(())
    }

    fn next(&self) -> Option<Job> {
        let mut state = self
            .0
            .wake
            .wait_while(self.lock(), |state| !state.closed && state.jobs.is_empty())
            .unwrap_or_else(|p| p.into_inner());
        state.jobs.pop_front()
    }

    fn worker(&self, load_image: &(dyn Fn(&str) -> bool + Sync)) {
        while let Some(job) = self.next() {
            let loaded = Instant::now() < self.0.deadline && load_image(&job.address);
            if !self.lock().closed {
                (job.finish)(loaded);
            }
        }
    }

    pub(crate) fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        let cancelled = std::mem::take(&mut state.jobs);
        drop(state);
        self.0.wake.notify_all();
        drop(cancelled);
    }
}

pub(crate) fn with_pool<T>(
    deadline: Instant,
    load_image: &(dyn Fn(&str) -> bool + Sync),
    run: impl FnOnce(ImageLoader) -> Result<T, VmError>,
) -> Result<T, VmError> {
    let loader = ImageLoader::new(deadline);
    thread::scope(|scope| {
        // Also wake workers on partial thread startup or VM boot failure.
        // A stalled VM retaining an ImageLoader cannot hold the scope open.
        struct Shutdown<'a>(&'a ImageLoader);
        impl Drop for Shutdown<'_> {
            fn drop(&mut self) {
                self.0.close();
            }
        }
        let _shutdown = Shutdown(&loader);
        for _ in 0..WORKERS {
            thread::Builder::new()
                .name("waa-image".into())
                .spawn_scoped(scope, || loader.worker(load_image))
                .map_err(|e| VmError::Failed(format!("启动 WAA 图片线程: {e}")))?;
        }
        let value = run(loader.clone())?;
        // A script cannot turn registration exhaustion into a successful
        // result by catching the native exception.
        if loader.lock().exhausted {
            return Err(VmError::Failed(EXHAUSTED.into()));
        }
        Ok(value)
    })
}
