//! Runtime-owned bounded sessions/listeners/saves; shutdown closes admission and joins accepted work.
use super::{session::wait_stopped, Binding, LoginError, Session, SessionStatus, SessionView};
use crate::{
    protocol::luma_oauth::Authorization,
    state::{AppState, GatewayShutdownHandle},
};
use parking_lot::Mutex;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    sync::{watch, Semaphore},
    task::JoinSet,
};

pub(super) struct WakeMutex<T> {
    inner: Mutex<T>,
    wake: Arc<tokio::sync::Notify>,
}

pub(super) struct WakeGuard<'a, T> {
    guard: parking_lot::MutexGuard<'a, T>,
    wake: &'a tokio::sync::Notify,
    mutated: bool,
}

impl<T> std::ops::Deref for WakeGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<T> std::ops::DerefMut for WakeGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.mutated = true;
        &mut self.guard
    }
}

impl<T> Drop for WakeGuard<'_, T> {
    fn drop(&mut self) {
        if self.mutated {
            self.wake.notify_one();
        }
    }
}

impl<T> WakeMutex<T> {
    fn new(value: T, wake: Arc<tokio::sync::Notify>) -> Self {
        Self {
            inner: Mutex::new(value),
            wake,
        }
    }
    pub(super) fn lock(&self) -> WakeGuard<'_, T> {
        WakeGuard {
            guard: self.inner.lock(),
            wake: &self.wake,
            mutated: false,
        }
    }
    fn lock_quiet(&self) -> parking_lot::MutexGuard<'_, T> {
        self.inner.lock()
    }
    fn get_mut(&mut self) -> &mut T {
        self.inner.get_mut()
    }
}

pub struct Registry {
    pub(super) sessions: WakeMutex<HashMap<String, Arc<Session>>>,
    pub(super) admissions: Semaphore,
    pub(super) creations: tokio::sync::RwLock<()>,
    pub(super) stop: watch::Sender<bool>,
    wake: Arc<tokio::sync::Notify>,
    worker: Mutex<Option<tokio::task::JoinHandle<()>>>,
    pub(super) operations: WakeMutex<JoinSet<()>>,
    pub(super) registrations: WakeMutex<HashMap<String, Arc<super::registration::Registration>>>,
}
impl Default for Registry {
    fn default() -> Self {
        let wake = Arc::new(tokio::sync::Notify::new());
        Self {
            sessions: WakeMutex::new(HashMap::new(), Arc::clone(&wake)),
            admissions: Semaphore::new(16),
            creations: tokio::sync::RwLock::new(()),
            stop: watch::channel(false).0,
            operations: WakeMutex::new(JoinSet::new(), Arc::clone(&wake)),
            registrations: WakeMutex::new(HashMap::new(), Arc::clone(&wake)),
            wake,
            worker: Mutex::new(None),
        }
    }
}
impl Registry {
    pub(crate) async fn create(
        &self,
        state: &Arc<AppState>,
        binding: Binding,
        http: rquest::Client,
    ) -> Result<Arc<Session>, crate::error::GatewayError> {
        self.create_with_ttl(state, binding, http, Duration::from_secs(1200))
            .await
    }
    pub(super) async fn create_with_ttl(
        &self,
        state: &Arc<AppState>,
        binding: Binding,
        http: rquest::Client,
        ttl: Duration,
    ) -> Result<Arc<Session>, crate::error::GatewayError> {
        let _creation = self
            .creations
            .try_read()
            .map_err(|_| super::login_error(LoginError::Stopped))?;
        if *self.stop.borrow() {
            return Err(super::login_error(LoginError::Stopped));
        }
        let _admission = self
            .admissions
            .try_acquire()
            .map_err(|_| super::login_error(LoginError::Capacity))?;
        super::validate_target(state, &binding)?;
        let mut auth = Authorization::new(&binding.client, &binding.redirect)
            .map_err(|e| super::login_error(e.into()))?;
        if binding.offline_access {
            // Old receipts default to code-only. Neither changing owner nor redirect upgrades a client.
            if super::registration_storage::load(state)
                .await?
                .iter()
                .any(|r| {
                    r.client_id.as_deref() == Some(binding.client.as_str())
                        && (!r.offline_access || r.redirect_uri != binding.redirect)
                })
            {
                return Err(crate::error::GatewayError::bad_request(
                    "A refresh-capable registered Luma client is required",
                )
                .with_code("luma_offline_client_required"));
            }
            auth = auth.with_offline_access();
        }
        let port = Authorization::callback_port(&binding.redirect)
            .map_err(|e| super::login_error(e.into()))?;
        {
            let mut sessions = self.sessions.lock();
            sessions.retain(|_, s| s.retain());
            if sessions.len() >= 16 {
                return Err(super::login_error(LoginError::Capacity));
            }
        }
        // Registration fixes this exact port; do not pick a different redirect on bind failure.
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))
            .await
            .map_err(|_| super::login_error(LoginError::Listener))?;
        super::validate_target(state, &binding)?;
        let mut sessions = self.sessions.lock();
        if *self.stop.borrow() {
            return Err(super::login_error(LoginError::Stopped));
        }
        sessions.retain(|_, s| s.retain());
        let mut operations = self.operations.lock();
        reap(&mut operations);
        if sessions.len() >= 16 || operations.len() >= 32 {
            return Err(super::login_error(LoginError::Capacity));
        }
        let session = Session::new(binding, auth, ttl);
        let task = super::listener::serve(listener, session.clone(), Arc::downgrade(state), http);
        #[cfg(test)]
        let task = crate::protocol::luma_oauth::test_support::inherit_endpoint(task);
        operations.spawn(task);
        sessions.insert(session.id().into(), session.clone());
        Ok(session)
    }
    pub(crate) fn get_owned(&self, id: &str, owner: &str) -> Result<Arc<Session>, LoginError> {
        self.sessions
            .lock()
            .get(id)
            .filter(|s| s.binding.owner == owner && s.retain())
            .cloned()
            .ok_or(LoginError::Unavailable)
    }
    pub(crate) fn start_import(
        &self,
        state: Arc<AppState>,
        id: &str,
        binding: &Binding,
    ) -> Result<SessionView, crate::error::GatewayError> {
        let sessions = self.sessions.lock();
        if *self.stop.borrow() {
            return Err(super::login_error(LoginError::Stopped));
        }
        let session = sessions
            .get(id)
            .filter(|s| s.binding == *binding && s.retain())
            .ok_or_else(|| super::login_error(LoginError::Unavailable))?;
        let mut operations = self.operations.lock();
        reap(&mut operations);
        if operations.len() >= 32
            && !matches!(
                session.view().status,
                SessionStatus::Importing
                    | SessionStatus::Succeeded
                    | SessionStatus::SaveUnconfirmed
            )
        {
            return Err(super::login_error(LoginError::Capacity));
        }
        if session.refresh.is_some() {
            if let Some(operation) = session.begin_refresh(false)? {
                let task = operation.run(state, session.clone());
                #[cfg(test)]
                let task = crate::protocol::luma_oauth::test_support::inherit_endpoint(task);
                operations.spawn(task);
            }
        } else if let Some(operation) = session.begin_save(&state, binding)? {
            operations.spawn(operation.run(state, session.clone()));
        }
        Ok(session.view())
    }
    fn sweep_active(&self) -> bool {
        let has_sessions = {
            let mut sessions = self.sessions.lock_quiet();
            sessions.retain(|_, s| s.retain());
            !sessions.is_empty()
        };
        let has_prepared_registrations =
            self.registrations
                .lock_quiet()
                .values()
                .fold(false, |active, receipt| {
                    let status = receipt.view().status;
                    active || status == super::RegistrationStatus::Prepared
                });
        let has_operations = {
            let mut operations = self.operations.lock_quiet();
            reap(&mut operations);
            !operations.is_empty()
        };
        has_sessions || has_prepared_registrations || has_operations
    }
    pub fn spawn(self: &Arc<Self>, shutdown: GatewayShutdownHandle) {
        let mut worker = self.worker.lock();
        if worker.is_some() || *self.stop.borrow() {
            return;
        }
        let weak = Arc::downgrade(self);
        let wake = Arc::clone(&self.wake);
        let mut stop = self.stop.subscribe();
        *worker = Some(tokio::spawn(async move {
            loop {
                let notified = wake.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                let Some(registry) = weak.upgrade() else {
                    break;
                };
                let active = registry.sweep_active();
                drop(registry);
                if active {
                    tokio::select! {
                        biased;
                        _ = shutdown.wait() => break,
                        _ = wait_stopped(&mut stop) => break,
                        _ = &mut notified => {},
                        _ = tokio::time::sleep(Duration::from_secs(1)) => {},
                    }
                } else {
                    tokio::select! {
                        biased;
                        _ = shutdown.wait() => break,
                        _ = wait_stopped(&mut stop) => break,
                        _ = &mut notified => {},
                    }
                }
            }
            if let Some(registry) = weak.upgrade() {
                registry.shutdown();
            }
        }));
    }
    pub fn shutdown(&self) {
        let mut sessions = self.sessions.lock();
        self.stop.send_replace(true);
        self.admissions.close();
        for receipt in self.registrations.lock().values() {
            receipt.cancel_prepared();
        }
        for session in sessions.values() {
            session.cancel();
        }
        sessions.clear();
    }
    pub async fn join(&self) {
        self.shutdown();
        let _creations = self.creations.write().await;
        let worker = self.worker.lock().take();
        if let Some(worker) = worker {
            if worker.await.is_err() {
                tracing::error!("Luma OAuth expiry owner failed");
            }
        }
        let mut operations = std::mem::take(&mut *self.operations.lock());
        while let Some(result) = operations.join_next().await {
            if result.is_err() {
                tracing::error!("Luma OAuth operation failed; save result may be unconfirmed");
            }
        }
    }
}
pub(super) fn reap(operations: &mut JoinSet<()>) {
    while let Some(result) = operations.try_join_next() {
        if result.is_err() {
            tracing::error!("Luma OAuth operation failed; save result may be unconfirmed");
        }
    }
}
impl Drop for Registry {
    fn drop(&mut self) {
        for session in self.sessions.get_mut().values() {
            session.cancel();
        }
        if let Some(worker) = self.worker.get_mut().take() {
            worker.abort();
        }
        // JoinSet aborts unfinished operations; their guards record an unconfirmed outcome.
    }
}
impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LumaLoginRegistry { sessions: <redacted> }")
    }
}
