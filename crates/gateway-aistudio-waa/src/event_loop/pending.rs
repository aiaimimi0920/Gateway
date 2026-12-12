//! Counter of outstanding page resource loads (Go's `sync.WaitGroup` in `Runtime.pending`).

use std::sync::{Condvar, Mutex};
use std::time::Instant;

#[derive(Default)]
pub struct Pending {
    count: Mutex<usize>,
    idle: Condvar,
}

impl Pending {
    pub fn add(&self) {
        *self
            .count
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) += 1;
    }

    pub fn done(&self) {
        let mut count = self
            .count
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        *count = count.saturating_sub(1);
        if *count == 0 {
            self.idle.notify_all();
        }
    }

    /// Waits until no load is outstanding; false when `deadline` passes first.
    pub fn wait_until(&self, deadline: Instant) -> bool {
        let mut count = self
            .count
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        while *count > 0 {
            let Some(left) = deadline
                .checked_duration_since(Instant::now())
                .filter(|left| !left.is_zero())
            else {
                return false;
            };
            count = self
                .idle
                .wait_timeout(count, left)
                .unwrap_or_else(|poison| poison.into_inner())
                .0;
        }
        true
    }
}
