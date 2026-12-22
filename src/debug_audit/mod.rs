//! Private, per-router flight recorder. Never use a caller-supplied request id as ownership.
mod capture;
mod compare;
mod disk;
mod evidence;
mod store;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::test_root;
mod transport;
use crate::{error::GatewayError, state::AppState};
use axum::{
    body::Body,
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
pub(crate) use capture::{bind, candidate, current, scope, Trace};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use tokio::sync::{mpsc, OnceCell, Semaphore};
pub(crate) use transport::{native, native_stream, plan, prepared, profiled, response, ws_frame};

pub(crate) fn now() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}
pub(crate) fn unavailable() -> GatewayError {
    GatewayError::service_unavailable(
        "Debug audit storage unavailable; check directory, permissions and free space",
    )
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Settings {
    enabled: bool,
    model: String,
    provider: String,
    protocol: String,
    key_id: String,
    session: String,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
    retention_hours: i64,
    max_mib: u64,
    reserve_mib: u64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            model: String::new(),
            provider: String::new(),
            protocol: String::new(),
            key_id: String::new(),
            session: String::new(),
            start_ms: None,
            end_ms: None,
            retention_hours: 24,
            max_mib: 1024,
            reserve_mib: 1024,
        }
    }
}
impl Settings {
    fn active(&self, at: i64) -> bool {
        self.enabled && self.start_ms.is_none_or(|v| at >= v) && self.end_ms.is_none_or(|v| at < v)
    }
    fn validate(&self) -> Result<(), GatewayError> {
        if !(1..=8760).contains(&self.retention_hours)
            || !(1..=1_048_576).contains(&self.max_mib)
            || !(16..=1_048_576).contains(&self.reserve_mib)
            || !matches!(
                self.protocol.as_str(),
                "" | "responses" | "chat_completions" | "messages" | "gemini" | "other"
            )
            || self.start_ms.zip(self.end_ms).is_some_and(|(s, e)| s >= e)
            || [self.start_ms, self.end_ms]
                .into_iter()
                .flatten()
                .any(|v| !(0..=253_402_214_399_999).contains(&v))
            || [
                &self.model,
                &self.provider,
                &self.protocol,
                &self.key_id,
                &self.session,
            ]
            .iter()
            .any(|s| s.len() > 512 || s.trim() != s.as_str() || s.contains(char::is_control))
        {
            return Err(GatewayError::bad_request(
                "Invalid Debug scope, time range or storage limits",
            ));
        }
        Ok(())
    }
}

pub(crate) struct Hub {
    root: PathBuf,
    store: OnceCell<Arc<store::Store>>,
    settings: arc_swap::ArcSwap<Settings>,
    generation: AtomicU64,
    suspended: std::sync::atomic::AtomicBool,
    dropped: AtomicU64,
    warning: parking_lot::Mutex<Option<&'static str>>,
    budget: Arc<Semaphore>,
    jobs: Arc<Semaphore>,
    tx: OnceCell<mpsc::Sender<capture::Record>>,
    write: tokio::sync::Mutex<()>,
    readers: Semaphore,
}
impl Hub {
    pub(crate) fn new(root: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            root,
            store: OnceCell::new(),
            settings: Default::default(),
            generation: AtomicU64::new((uuid::Uuid::new_v4().as_u128() as u64) >> 16),
            suspended: Default::default(),
            dropped: AtomicU64::new(0),
            warning: Default::default(),
            budget: Arc::new(Semaphore::new(128 << 20)),
            jobs: Arc::new(Semaphore::new(64)),
            tx: OnceCell::new(),
            write: Default::default(),
            readers: Semaphore::new(2),
        })
    }
    fn fail(&self, reason: &'static str) {
        if matches!(
            reason,
            "capacity_reached" | "disk_reserve" | "storage_write_failed" | "storage_read_failed"
        ) {
            self.suspended.store(true, Ordering::Release);
        }
        self.dropped.fetch_add(1, Ordering::Relaxed);
        let mut warning = self.warning.lock();
        if *warning != Some(reason) {
            tracing::warn!(reason, "Debug audit capture unavailable");
            *warning = Some(reason);
        }
    }
    async fn open(self: &Arc<Self>) -> Result<&Arc<store::Store>, GatewayError> {
        self.store.get_or_try_init(|| async {
            let (db, settings) = store::Store::open(&self.root).await.map_err(|_| unavailable())?;
            self.settings.store(Arc::new(settings));
            let (tx, mut rx) = mpsc::channel::<capture::Record>(64);
            let weak = Arc::downgrade(self);
            self.tx.set(tx).map_err(|_| unavailable())?;
            tokio::spawn(async move {
                let mut timer = tokio::time::interval(std::time::Duration::from_secs(60));
                loop {
                    let job = tokio::select! {
                        v = rx.recv() => match v { Some(record) => Some(record), None => break },
                        _ = timer.tick() => None,
                    };
                    let Some(hub) = weak.upgrade() else { break };
                    let Some(store) = hub.store.get() else { continue };
                    if let Some(record) = job {
                        store.save(&hub, record).await;
                    } else if store.rotate(&hub).await.is_err() {
                        hub.fail("rotation_failed");
                    }
                }
            });
            Ok(Arc::new(db))
        }).await
    }
    pub(crate) async fn status(self: &Arc<Self>) -> Result<Value, GatewayError> {
        let db = self.open().await?;
        let _lock = self.write.lock().await;
        let (count, bytes, cleared) = db.stats().await.map_err(|_| unavailable())?;
        let settings = self.settings.load_full();
        Ok(
            json!({"settings":&*settings,"active":settings.active(now()) && !self.suspended.load(Ordering::Acquire),"count":count,"bytes":bytes,"lastClearMs":cleared,"warning":*self.warning.lock(),"dropped":self.dropped.load(Ordering::Relaxed),"directory":self.root,"pending":64-self.jobs.available_permits(),"generation":self.generation.load(Ordering::Acquire)}),
        )
    }
    pub(crate) async fn configure(
        self: &Arc<Self>,
        settings: Settings,
    ) -> Result<Value, GatewayError> {
        settings.validate()?;
        let db = self.open().await?;
        let guard = self.write.lock().await;
        db.configure(&settings).await.map_err(|_| unavailable())?;
        self.settings.store(Arc::new(settings));
        self.suspended.store(false, Ordering::Release);
        *self.warning.lock() = None;
        drop(guard);
        self.status().await
    }
    pub(crate) async fn clear(self: &Arc<Self>, generation: u64) -> Result<Value, GatewayError> {
        let db = self.open().await?;
        let guard = self.write.lock().await;
        if generation != self.generation.load(Ordering::Acquire) {
            return Err(GatewayError::conflict("Refresh Debug clear preview"));
        }
        // Advance before SQL, even on cancellation. A stale job can never commit after this barrier.
        self.generation.fetch_add(1, Ordering::AcqRel);
        db.clear().await.map_err(|_| unavailable())?;
        self.suspended.store(false, Ordering::Release);
        *self.warning.lock() = None;
        drop(guard);
        self.status().await
    }
    pub(crate) async fn detail(
        self: &Arc<Self>,
        id: String,
        other: Option<String>,
        raw: bool,
    ) -> Result<Value, GatewayError> {
        let _slot = self.readers.try_acquire().map_err(|_| unavailable())?;
        self.open()
            .await?
            .detail(id, other, raw)
            .await
            .map_err(|_| unavailable())
    }
}

pub(crate) fn runtime(state: &AppState) -> Arc<Hub> {
    let root = std::env::var_os("GATEWAY_DEBUG_AUDIT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            state
                .console_auth
                .admin_path()
                .with_file_name("debug-audit")
        });
    let hub = Hub::new(root);
    if disk::valid_root(&hub.root)
        && hub.root.join("audit.sqlite3").is_file()
        && tokio::runtime::Handle::try_current().is_ok()
    {
        let startup = hub.clone();
        tokio::spawn(async move {
            if startup.open().await.is_err() {
                startup.fail("storage_unavailable");
            }
        });
    }
    hub
}

pub(crate) async fn observe(State(hub): State<Arc<Hub>>, request: Request, next: Next) -> Response {
    if !hub.settings.load().enabled
        || (request.method() != "POST"
            && !(request.uri().path().starts_with("/v1/responses/")
                && matches!(request.method().as_str(), "GET" | "DELETE")))
    {
        return next.run(request).await;
    }
    let Some(trace) = Trace::start(
        &hub,
        request.headers(),
        request.uri(),
        request.method().as_str(),
    ) else {
        return next.run(request).await;
    };
    let request = request.map(|body| Body::new(transport::Tap::new(body, trace.clone(), "entry")));
    let response = scope(Some(trace.clone()), next.run(request)).await;
    trace.status("client", response.status().as_u16(), response.headers());
    response.map(|body| Body::new(transport::Tap::new(body, trace, "client")))
}
