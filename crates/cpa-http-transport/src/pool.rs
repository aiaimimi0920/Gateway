//! Bounded origin pool. HTTP/1 owns its slot through EOF; HTTP/2 multiplexes.
use crate::{dial, wire, Error, Profile, Result};
use http::{Request, Response, Uri};
use hyper_util::client::proxy::matcher::Matcher;
use rama_boring::ssl::SslConnector;
use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex as StdMutex},
    time::Duration,
};
use tokio::{
    sync::{watch, Mutex, Notify, OwnedMutexGuard, OwnedSemaphorePermit, Semaphore},
    task::JoinHandle,
    time::Instant,
};
use wreq_proto::{
    body::Incoming,
    conn::{http1, http2},
    rt::Executor,
};

const IDLE_POOL_TIMEOUT: Duration = Duration::from_secs(25);
type Slot = Arc<Mutex<Option<Connection>>>;
type Activity = watch::Sender<(usize, Instant)>;

#[derive(Clone)]
struct TokioExecutor;
impl<F: Future<Output = ()> + Send + 'static> Executor<F> for TokioExecutor {
    fn execute(&self, future: F) {
        tokio::spawn(future);
    }
}

enum Sender {
    H1(http1::SendRequest<rquest::Body>),
    H2(http2::SendRequest<rquest::Body>),
}
struct Connection {
    sender: Sender,
    driver: JoinHandle<()>,
    activity: Activity,
}
impl Drop for Connection {
    fn drop(&mut self) {
        // If an evicted HTTP/2 connection still has active streams leased, let its
        // driver task finish draining naturally instead of aborting mid-stream.
        if matches!(self.sender, Sender::H2(_)) && self.activity.borrow().0 > 0 {
            return;
        }
        self.driver.abort();
    }
}

// Before response headers, cancellation leaves no reusable HTTP/1 exchange boundary.
// Invalidate under the origin lock before a subsequent explicit request can acquire it.
struct H1Pending(Option<OwnedMutexGuard<Option<Connection>>>);
impl Drop for H1Pending {
    fn drop(&mut self) {
        if let Some(guard) = self.0.as_mut() {
            **guard = None;
        }
    }
}

pub(crate) struct Lease {
    activity: Activity,
    _slot: Slot,
    _h1: Option<OwnedMutexGuard<Option<Connection>>>,
    _admission: OwnedSemaphorePermit,
    pub(crate) body_complete: bool,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if !self.body_complete {
            if let Some(guard) = self._h1.as_mut() {
                **guard = None;
            }
        }
        self.activity.send_modify(|(count, last)| {
            *count -= 1;
            *last = Instant::now();
        });
    }
}

#[derive(Default)]
struct PoolState {
    slots: HashMap<String, Vec<Slot>>,
    connecting: HashMap<String, Arc<Notify>>,
}

pub(crate) struct Pool {
    state: StdMutex<PoolState>,
}

impl Default for Pool {
    fn default() -> Self {
        Self {
            state: StdMutex::new(PoolState::default()),
        }
    }
}

struct InflightGuard<'a> {
    pool: &'a Pool,
    key: Option<String>,
    notify: Arc<Notify>,
}

impl Drop for InflightGuard<'_> {
    fn drop(&mut self) {
        if let Some(key) = self.key.take() {
            let mut state = self.pool.state.lock().unwrap_or_else(|e| e.into_inner());
            if state
                .connecting
                .get(&key)
                .is_some_and(|current| Arc::ptr_eq(current, &self.notify))
            {
                state.connecting.remove(&key);
            }
        }
        self.notify.notify_waiters();
    }
}

impl Pool {
    pub(crate) async fn send(
        &self,
        origin: &Uri,
        request: Request<rquest::Body>,
        tls: &SslConnector,
        proxy: &Matcher,
        profile: Profile,
        admission: OwnedSemaphorePermit,
    ) -> Result<(Response<Incoming>, Lease)> {
        self.send_with(origin, request, profile, admission, || {
            open(origin, tls, proxy, profile)
        })
        .await
    }

    async fn send_with<F, Fut>(
        &self,
        origin: &Uri,
        mut request: Request<rquest::Body>,
        profile: Profile,
        admission: OwnedSemaphorePermit,
        mut connect_fn: F,
    ) -> Result<(Response<Incoming>, Lease)>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<Connection>>,
    {
        let key = format!(
            "{}://{}",
            origin.scheme_str().ok_or(Error::Target)?,
            origin.authority().ok_or(Error::Target)?
        );
        let coalesce_h2 = origin.scheme_str() == Some("https");
        // Declare `inflight_guard` before `guard` so on cancellation/error `guard` drops
        // first (unlocking the slot) and `inflight_guard` drops second (waking waiters).
        let mut inflight_guard: Option<InflightGuard<'_>> = None;
        let (slot, mut guard) = loop {
            let waited = {
                let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(list) = state.slots.get(&key) {
                    let live = list.iter().find_map(|slot| {
                        let mut guard = slot.clone().try_lock_owned().ok()?;
                        if guard.as_ref().is_some_and(|c| c.driver.is_finished()) {
                            *guard = None;
                        }
                        guard.is_some().then(|| (slot.clone(), guard))
                    });
                    if let Some(live) = live {
                        break live;
                    }
                }
                if coalesce_h2 {
                    state.connecting.get(&key).cloned()
                } else {
                    None
                }
            };
            if let Some(notify) = waited {
                let notified = notify.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                let still_connecting = {
                    let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    state
                        .connecting
                        .get(&key)
                        .is_some_and(|current| Arc::ptr_eq(current, &notify))
                };
                if still_connecting {
                    notified.await;
                }
                continue;
            }
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(list) = state.slots.get(&key) {
                let live = list.iter().find_map(|slot| {
                    let mut guard = slot.clone().try_lock_owned().ok()?;
                    if guard.as_ref().is_some_and(|c| c.driver.is_finished()) {
                        *guard = None;
                    }
                    guard.is_some().then(|| (slot.clone(), guard))
                });
                if let Some(live) = live {
                    break live;
                }
            }
            if coalesce_h2 && state.connecting.contains_key(&key) {
                continue;
            }
            // Global bounds include idle connections. Evict only unleased idle slots.
            if (!state.slots.contains_key(&key) && state.slots.len() >= 64)
                || state.slots.values().map(Vec::len).sum::<usize>() >= 128
            {
                state.slots.retain(|_, list| {
                    list.retain(|slot| Arc::strong_count(slot) > 1);
                    !list.is_empty()
                });
            }
            if !state.slots.contains_key(&key) && state.slots.len() >= 64 {
                return Err(Error::Capacity);
            }
            let count = state.slots.values().map(Vec::len).sum::<usize>();
            let list = state.slots.entry(key.clone()).or_default();
            // Reserve under the index lock: two concurrent callers must not both choose
            // one idle HTTP/1 slot and serialize behind its subsequently leased body.
            let chosen = if let Some(idle) = list.iter().find_map(|slot| {
                slot.clone()
                    .try_lock_owned()
                    .ok()
                    .map(|guard| (slot.clone(), guard))
            }) {
                idle
            } else {
                if count >= 128 {
                    return Err(Error::Capacity);
                }
                let slot = Slot::default();
                let guard = slot.clone().try_lock_owned().expect("new unshared slot");
                list.push(slot.clone());
                (slot, guard)
            };
            if coalesce_h2 {
                let notify = Arc::new(Notify::new());
                state.connecting.insert(key.clone(), Arc::clone(&notify));
                inflight_guard = Some(InflightGuard {
                    pool: self,
                    key: Some(key),
                    notify,
                });
            }
            break chosen;
        };
        if guard.as_ref().is_some_and(|c| c.driver.is_finished()) {
            *guard = None;
        }
        if guard.is_none() {
            // A managed response can be long-lived, but DNS/TCP/TLS setup cannot hang forever.
            *guard = Some(
                tokio::time::timeout(Duration::from_secs(15), connect_fn())
                    .await
                    .map_err(|_| Error::Timeout)??,
            );
        }
        let conn = guard.as_mut().ok_or(Error::Network)?;
        let activity = conn.activity.clone();
        activity.send_modify(|(count, _)| *count += 1);
        let mut lease = Lease {
            activity,
            _slot: slot,
            _h1: None,
            _admission: admission,
            body_complete: false,
        };
        match &mut conn.sender {
            Sender::H1(_) => {
                // Release H2 coalescing waiters as soon as H1 ALPN is known so parallel H1
                // requests open independent slots instead of waiting on this request's headers.
                drop(inflight_guard.take());
                wire::prepare_profile(&mut request, false, profile)?;
                let mut pending = H1Pending(Some(guard));
                let connection = pending
                    .0
                    .as_mut()
                    .and_then(|guard| guard.as_mut())
                    .ok_or(Error::Network)?;
                let Sender::H1(sender) = &mut connection.sender else {
                    unreachable!()
                };
                sender.ready().await.map_err(|_| Error::Network)?;
                let result = sender
                    .try_send_request(request)
                    .await
                    .map_err(|_| Error::Network)?;
                lease._h1 = pending.0.take();
                Ok((result, lease))
            }
            Sender::H2(sender) => {
                let mut ready_sender = sender.clone();
                if ready_sender.ready().await.is_err() {
                    // Upstream sent GOAWAY or closed new-stream admission: evict the stale H2
                    // connection from this slot (in-flight streams keep running) and dial fresh.
                    *guard = Some(
                        tokio::time::timeout(Duration::from_secs(15), connect_fn())
                            .await
                            .map_err(|_| Error::Timeout)??,
                    );
                    let conn = guard.as_mut().ok_or(Error::Network)?;
                    conn.activity.send_modify(|(count, _)| *count += 1);
                    lease.activity.send_modify(|(count, last)| {
                        *count -= 1;
                        *last = Instant::now();
                    });
                    lease.activity = conn.activity.clone();
                    match &mut conn.sender {
                        Sender::H2(fresh) => {
                            ready_sender = fresh.clone();
                            drop(guard);
                            drop(inflight_guard.take());
                            ready_sender.ready().await.map_err(|_| Error::Network)?;
                        }
                        Sender::H1(_) => {
                            drop(inflight_guard.take());
                            wire::prepare_profile(&mut request, false, profile)?;
                            let mut pending = H1Pending(Some(guard));
                            let connection = pending
                                .0
                                .as_mut()
                                .and_then(|g| g.as_mut())
                                .ok_or(Error::Network)?;
                            let Sender::H1(h1) = &mut connection.sender else {
                                unreachable!()
                            };
                            h1.ready().await.map_err(|_| Error::Network)?;
                            let result = h1
                                .try_send_request(request)
                                .await
                                .map_err(|_| Error::Network)?;
                            lease._h1 = pending.0.take();
                            return Ok((result, lease));
                        }
                    }
                } else {
                    drop(guard);
                    drop(inflight_guard.take());
                }
                wire::prepare_profile(&mut request, true, profile)?;
                let result = ready_sender
                    .try_send_request(request)
                    .await
                    .map_err(|_| Error::Network)?;
                Ok((result, lease))
            }
        }
    }
}

async fn idle(mut activity: watch::Receiver<(usize, Instant)>) {
    loop {
        let (count, last) = *activity.borrow_and_update();
        if count == 0 {
            tokio::select! {
                _ = tokio::time::sleep_until(last + IDLE_POOL_TIMEOUT) => return,
                value = activity.changed() => { if value.is_err() { return; } }
            }
        } else if activity.changed().await.is_err() {
            return;
        }
    }
}

async fn open(
    origin: &Uri,
    tls: &SslConnector,
    proxy: &Matcher,
    profile: Profile,
) -> Result<Connection> {
    let (io, h2) = dial::connect(origin, tls, proxy, profile).await?;
    let (activity, receiver) = watch::channel((0, Instant::now()));
    let (sender, driver) = if h2 {
        let (sender, conn) = http2::Builder::new(TokioExecutor)
            .options(wire::options())
            .handshake(io)
            .await
            .map_err(|_| Error::Network)?;
        (
            Sender::H2(sender),
            tokio::spawn(async move {
                tokio::select! { _ = conn => {}, _ = idle(receiver) => {} }
            }),
        )
    } else {
        let (sender, conn) = http1::Builder::default()
            .handshake(io)
            .await
            .map_err(|_| Error::Network)?;
        (
            Sender::H1(sender),
            tokio::spawn(async move {
                tokio::select! { _ = conn => {}, _ = idle(receiver) => {} }
            }),
        )
    };
    Ok(Connection {
        sender,
        driver,
        activity,
    })
}

pub(crate) fn admission() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(128))
}

#[cfg(test)]
#[path = "pool_tests.rs"]
mod tests;
