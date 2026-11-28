//! Per-runtime bounds cover discovery admission, pending listeners and detached accepted saves.
use super::{session::wait_stopped, Binding, LoginError, Session, SessionView};
use crate::{
    protocol::dim_oauth::{Authorization, OAuthClient},
    state::{AppState, GatewayShutdownHandle},
};
use parking_lot::Mutex;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    sync::{watch, Semaphore},
    task::JoinSet,
};

pub struct Registry {
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    admissions: Semaphore,
    creations: tokio::sync::RwLock<()>,
    stop: watch::Sender<bool>,
    wake: Arc<tokio::sync::Notify>,
    worker: Mutex<Option<tokio::task::JoinHandle<()>>>,
    operations: Mutex<JoinSet<()>>,
}
impl Default for Registry {
    fn default() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            admissions: Semaphore::new(16),
            creations: tokio::sync::RwLock::new(()),
            stop: watch::channel(false).0,
            wake: Arc::new(tokio::sync::Notify::new()),
            worker: Mutex::new(None),
            operations: Mutex::new(JoinSet::new()),
        }
    }
}
impl Registry {
    pub(crate) async fn create(
        &self,
        state: &Arc<AppState>,
        binding: Binding,
        client: OAuthClient,
        redirect: &str,
        http: rquest::Client,
    ) -> Result<Arc<Session>, crate::error::GatewayError> {
        self.create_with_ttl(
            state,
            binding,
            client,
            redirect,
            http,
            Duration::from_secs(300),
        )
        .await
    }
    pub(super) async fn create_with_ttl(
        &self,
        state: &Arc<AppState>,
        binding: Binding,
        client: OAuthClient,
        redirect: &str,
        http: rquest::Client,
        ttl: Duration,
    ) -> Result<Arc<Session>, crate::error::GatewayError> {
        if !cfg!(feature = "line-dim-user-oauth") {
            return Err(super::login_error(LoginError::FeatureDisabled));
        }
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
        if client.site() != binding.site {
            return Err(super::login_error(LoginError::Unavailable));
        }
        let port =
            Authorization::callback_port(redirect).map_err(|e| super::login_error(e.into()))?;
        {
            let mut sessions = self.sessions.lock();
            if *self.stop.borrow() {
                return Err(super::login_error(LoginError::Stopped));
            }
            sessions.retain(|_, s| s.retain());
            if sessions.len() >= 16 {
                return Err(super::login_error(LoginError::Capacity));
            }
        }
        // Bind exactly the explicitly registered callback port. Never silently choose another URI.
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))
            .await
            .map_err(|_| super::login_error(LoginError::Listener))?;
        let mut stop = self.stop.subscribe();
        let metadata = tokio::select! { biased;
            _=wait_stopped(&mut stop)=>return Err(super::login_error(LoginError::Stopped)),
            result=client.discover(&http)=>result.map_err(|e| super::login_error(e.into()))?,
        };
        super::validate_target(state, &binding)?;
        let auth =
            Authorization::new(metadata, redirect).map_err(|e| super::login_error(e.into()))?;
        // Shutdown shares this lock with final admission; no awaited I/O is performed under it.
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
        let task = crate::protocol::dim_oauth::test_support::inherit_origin(task);
        operations.spawn(task);
        sessions.insert(session.id().into(), session.clone());
        self.wake.notify_one();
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
                super::SessionStatus::Importing
                    | super::SessionStatus::Succeeded
                    | super::SessionStatus::SaveUnconfirmed
            )
        {
            return Err(super::login_error(LoginError::Capacity));
        }
        if let Some(operation) = session.begin_save(&state, binding)? {
            let task = operation.run(state, session.clone());
            #[cfg(test)]
            let task = crate::protocol::dim_oauth::test_support::inherit_origin(task);
            operations.spawn(task);
            self.wake.notify_one();
        }
        Ok(session.view())
    }
    fn sweep_active(&self) -> bool {
        let has_sessions = {
            let mut sessions = self.sessions.lock();
            sessions.retain(|_, s| s.retain());
            !sessions.is_empty()
        };
        let has_operations = {
            let mut operations = self.operations.lock();
            reap(&mut operations);
            !operations.is_empty()
        };
        has_sessions || has_operations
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
        for session in sessions.values() {
            session.cancel();
        }
        sessions.clear();
    }
    pub async fn join(&self) {
        self.shutdown();
        // Await caller-owned discovery futures too; their stop branch drops any bound listener.
        let _creations = self.creations.write().await;
        let worker = self.worker.lock().take();
        if let Some(worker) = worker {
            if worker.await.is_err() {
                tracing::error!("DIM OAuth expiry owner failed");
            }
        }
        let mut operations = std::mem::take(&mut *self.operations.lock());
        while let Some(result) = operations.join_next().await {
            if result.is_err() {
                tracing::error!("DIM OAuth operation failed; save result may be unconfirmed");
            }
        }
    }
}
fn reap(operations: &mut JoinSet<()>) {
    while let Some(result) = operations.try_join_next() {
        if result.is_err() {
            tracing::error!("DIM OAuth operation failed; save result may be unconfirmed");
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
        // JoinSet aborts unjoined work; SaveGuard retains an unconfirmed receipt.
    }
}
impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DimLoginRegistry { sessions: <redacted> }")
    }
}

#[cfg(test)]
mod tests;
