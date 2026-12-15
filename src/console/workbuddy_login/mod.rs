//! One bounded task owns the challenge and the resulting secrets until consent or cancellation.
//! Readers see only progress; saving is an atomic one-way transition and survives HTTP disconnect.
mod persistence;

use crate::{error::GatewayError, protocol::workbuddy::login::Challenge, state::AppState};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
    time::Duration,
};
use tokio::{
    sync::{Notify, Semaphore},
    task::JoinSet,
    time::Instant,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Binding {
    provider_id: String,
    expected_revision: String,
    credential_id: Option<String>,
}

pub(crate) fn unavailable() -> GatewayError {
    GatewayError::bad_request(
        "WorkBuddy login unavailable; verify the saved account and start again.",
    )
    .with_code("workbuddy_login_rejected")
}

#[derive(Default)]
struct Pool {
    stopped: bool,
    sessions: HashMap<String, Arc<Session>>,
    tasks: JoinSet<()>,
}
pub(crate) struct Registry {
    pool: Mutex<Pool>,
    admission: Semaphore,
}
impl Default for Registry {
    fn default() -> Self {
        Self {
            pool: Mutex::default(),
            admission: Semaphore::new(8),
        }
    }
}
impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WorkBuddyRegistry { <redacted> }")
    }
}
impl Registry {
    pub(crate) async fn create(
        &self,
        state: &Arc<AppState>,
        owner: String,
        b: Binding,
    ) -> Result<Value, GatewayError> {
        let _permit = self.admission.try_acquire().map_err(|_| unavailable())?;
        let (_, _, region) = persistence::target(state, &b)?;
        let (challenge, url) = Challenge::start(region)
            .await
            .map_err(|code| unavailable().with_code(code))?;
        persistence::target(state, &b)?;
        let mut pool = self.pool.lock();
        while let Some(result) = pool.tasks.try_join_next() {
            if result.is_err() {
                tracing::error!("WorkBuddy login task terminated unexpectedly");
            }
        }
        pool.sessions.retain(|_, s| s.retain());
        if pool.stopped || pool.sessions.len() >= 32 || pool.tasks.len() >= 16 {
            return Err(unavailable());
        }
        let session = Arc::new(Session {
            id: uuid::Uuid::new_v4().to_string(),
            owner,
            binding: b,
            deadline: Instant::now() + Duration::from_secs(600),
            progress: Mutex::new(Phase::Waiting),
            changed: Notify::new(),
        });
        // Only the grant-protected creation response carries the single-use authorization URL.
        let mut result = session.view();
        result["authorizationUrl"] = json!(url);
        let worker = session.clone().run(Arc::downgrade(state), challenge);
        #[cfg(test)]
        let worker = crate::protocol::workbuddy::login::ORIGIN
            .scope(crate::protocol::workbuddy::login::ORIGIN.get(), worker);
        pool.tasks.spawn(worker);
        pool.sessions.insert(session.id.clone(), session);
        Ok(result)
    }
    pub(crate) fn owned(&self, id: &str, owner: &str) -> Result<Arc<Session>, GatewayError> {
        self.pool
            .lock()
            .sessions
            .get(id)
            .filter(|s| s.owner == owner && s.retain())
            .cloned()
            .ok_or_else(unavailable)
    }
    pub(crate) async fn join(&self) {
        self.admission.close();
        let mut tasks = {
            let mut pool = self.pool.lock();
            pool.stopped = true;
            for (_, session) in pool.sessions.drain() {
                session.cancel();
            }
            std::mem::take(&mut pool.tasks)
        };
        while let Some(r) = tasks.join_next().await {
            if r.is_err() {
                tracing::error!("WorkBuddy login task failed during shutdown");
            }
        }
    }
}

enum Phase {
    Waiting,
    Ready(String, usize),
    Importing,
    End(
        Instant,
        &'static str,
        Option<&'static str>,
        Option<(String, String)>,
    ),
}
impl Phase {
    fn end(status: &'static str, error: Option<&'static str>) -> Self {
        Self::End(Instant::now(), status, error, None)
    }
    fn pending(&self) -> bool {
        matches!(self, Self::Waiting | Self::Ready(..))
    }
}
pub(crate) struct Session {
    id: String,
    owner: String,
    binding: Binding,
    deadline: Instant,
    progress: Mutex<Phase>,
    changed: Notify,
}
impl Session {
    fn retain(&self) -> bool {
        !matches!(&*self.progress.lock(),Phase::End(time,..) if time.elapsed()>=Duration::from_secs(300))
    }
    pub(crate) fn view(&self) -> Value {
        let mut result = json!({"id":self.id,"providerId":self.binding.provider_id,"expectedRevision":self.binding.expected_revision,
            "targetCredentialId":self.binding.credential_id,"credentialId":null,"savedRevision":null});
        let status = match &*self.progress.lock() {
            Phase::Waiting => "waiting_user",
            Phase::Ready(name, count) => {
                result["accountName"] = json!(name);
                result["modelCount"] = json!(count);
                "ready"
            }
            Phase::Importing => "importing",
            Phase::End(_, status, error, receipt) => {
                if let Some((id, revision)) = receipt {
                    result["credentialId"] = json!(id);
                    result["savedRevision"] = json!(revision);
                }
                result["errorCode"] = json!(error);
                *status
            }
        };
        result["status"] = json!(status);
        result
    }
    fn cancel(&self) {
        let mut phase = self.progress.lock();
        if phase.pending() {
            *phase = Phase::end("cancelled", None);
            self.changed.notify_one();
        }
    }
    pub(crate) fn act(
        &self,
        state: &AppState,
        revision: &str,
        action: &str,
    ) -> Result<Value, GatewayError> {
        if revision != self.binding.expected_revision {
            return Err(unavailable());
        }
        match action {
            "cancel" => self.cancel(),
            "import" => {
                let mut phase = self.progress.lock();
                match &*phase {
                    Phase::Ready(..) if Instant::now() < self.deadline => {
                        persistence::target(state, &self.binding)?;
                        *phase = Phase::Importing;
                        self.changed.notify_one();
                    }
                    Phase::Importing | Phase::End(_, "succeeded" | "save_unconfirmed", ..) => {}
                    _ => return Err(unavailable()),
                }
            }
            _ => return Err(unavailable()),
        }
        Ok(self.view())
    }
    async fn run(self: Arc<Self>, state: Weak<AppState>, challenge: Challenge) {
        let receive = async {
            let account = challenge.receive().await?;
            let app = state.upgrade().ok_or("workbuddy_login_stopped")?;
            persistence::Material::load(&app, &self.binding, account).await
        };
        let material = tokio::select! {
            biased;
            _=self.changed.notified()=>return,
            result=tokio::time::timeout_at(self.deadline,receive)=>{
                let mut phase=self.progress.lock();
                if !matches!(*phase,Phase::Waiting){return;}
                match result{
                    Ok(Ok(m))=>{
                        let (name,count)=m.preview();
                        *phase=Phase::Ready(name,count);
                        m
                    }
                    Ok(Err(code))=>{*phase=Phase::end("failed",Some(code));return;}
                    Err(_)=>{*phase=Phase::end("expired",None);return;}
                }
            }
        };
        // Notify retains an import accepted between publication of Ready and this await.
        let _ = tokio::time::timeout_at(self.deadline, self.changed.notified()).await;
        {
            let mut phase = self.progress.lock();
            if phase.pending() {
                *phase = Phase::end("expired", None);
            }
            if !matches!(*phase, Phase::Importing) {
                return;
            }
        }
        let Some(app) = state.upgrade() else {
            *self.progress.lock() = Phase::end("failed", Some("workbuddy_login_rejected"));
            return;
        };
        let result = tokio::time::timeout(
            Duration::from_secs(20),
            material.commit(&app, &self.binding),
        )
        .await;
        *self.progress.lock() = match result {
            Ok(persistence::CommitOutcome::Saved(id, rev)) => {
                Phase::End(Instant::now(), "succeeded", None, Some((id, rev)))
            }
            Ok(persistence::CommitOutcome::Rejected(code)) => Phase::end("failed", Some(code)),
            Ok(persistence::CommitOutcome::Unconfirmed) | Err(_) => {
                Phase::end("save_unconfirmed", Some("workbuddy_login_save_unconfirmed"))
            }
        };
    }
}
