//! One mutable cloud thread has exactly one local head; atomic claims prevent branching/replay.
use super::{
    events::Events,
    history::{self, History},
    invalid,
    transport::{Ndjson, Rpc},
    ContinuationPin,
};
use crate::{
    error::GatewayError,
    protocol::{
        canonical::{CanonicalRelayRequest, MessageRole},
        dots::request::Prepared,
    },
    routing::candidate::ProviderAccountPayload,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::Instant,
};

pub(super) const CAPACITY: usize = 64;
pub(super) const PENDING_TTL: Duration = Duration::from_secs(120);
const READY_TTL: Duration = Duration::from_secs(600);

#[derive(Clone)]
pub(super) struct Binding {
    pub key: String,
    pub caller: String,
    pub pin: ContinuationPin,
}

impl Binding {
    pub fn new(provider: &str, payload: &ProviderAccountPayload, model: &str) -> Self {
        // A missing authentication scope never establishes a reusable session owner.
        let caller = crate::upstream::request_identity_context::current()
            .map(|context| context.caller_scope)
            .unwrap_or_default();
        let account = payload.headers.iter().find_map(|(name, value)| {
            name.eq_ignore_ascii_case("chatgpt-account-id")
                .then_some(value)
        });
        let key = format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&json!([
                    caller,
                    provider,
                    payload.credential_id,
                    payload.api_key,
                    account,
                    model
                ]))
                .expect("scalar binding serialization")
            )
        );
        Self {
            key,
            caller,
            pin: ContinuationPin {
                provider_account_id: provider.into(),
                credential_id: payload.credential_id.clone(),
                model: model.into(),
            },
        }
    }
}

#[derive(Clone)]
pub(crate) struct Runtime {
    pub(super) slots: Arc<Semaphore>,
    pub(super) pending: Arc<Mutex<HashMap<String, Pending>>>,
    pub(super) tool_image_steer_bridge: bool,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            slots: Arc::new(Semaphore::new(CAPACITY)),
            pending: Arc::new(Mutex::new(HashMap::new())),
            tool_image_steer_bridge: super::tool_image_bridge::configured(
                std::env::var("GATEWAY_DOTS_TOOL_IMAGE_STEER_BRIDGE")
                    .ok()
                    .as_deref(),
            ),
        }
    }
}

pub(super) struct Pending {
    pub binding: Binding,
    pub signature: String,
    pub expires: Instant,
    pub session: Session,
    pub _timer: ExpiryTimer,
}

pub(super) struct ExpiryTimer(pub tokio::task::JoinHandle<()>);
impl Drop for ExpiryTimer {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(super) struct Session {
    pub rpc: Rpc,
    pub wire: Option<Ndjson>,
    pub events: Events,
    pub permit: Option<OwnedSemaphorePermit>,
    pub history: History,
    pub full_history: bool,
    pub image_replay: super::tool_image_history::ImageReplay,
    pub response_id: String,
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.events.complete {
            return;
        }
        let rpc = self.rpc.clone();
        let thread = self.events.thread.clone();
        let turn = self.events.turn.clone();
        let permit = self.permit.take();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let _permit = permit;
                let result = tokio::time::timeout(
                    Duration::from_secs(5),
                    rpc.thread("InterruptTurn", json!({"threadId":thread,"turnId":turn})),
                )
                .await;
                if !matches!(result, Ok(Ok(_))) {
                    tracing::warn!("Dots InterruptTurn cleanup was not confirmed");
                }
            });
        }
    }
}

fn missing() -> GatewayError {
    conflict(
        "dots_continuation_missing",
        "Dots 续轮不存在、已到期、不是最新响应或不属于该调用方；未重放。",
    )
}

fn conflict(code: &'static str, message: &'static str) -> GatewayError {
    let mut error = invalid(code, message);
    error.http_status = Some(409);
    error
}

fn call_ids(request: &CanonicalRelayRequest) -> Vec<&str> {
    request
        .messages
        .iter()
        .rev()
        .take_while(|message| message.role == MessageRole::Tool)
        .filter_map(|m| m.tool_call_id.as_deref())
        .filter(|id| id.starts_with("call_dots_"))
        .collect()
}

impl Runtime {
    pub(crate) fn continuation_pin(
        &self,
        request: &CanonicalRelayRequest,
        caller_scope: &str,
    ) -> Result<Option<ContinuationPin>, GatewayError> {
        let previous = request
            .previous_response_id
            .as_deref()
            .filter(|id| id.starts_with("resp_dots_"));
        let calls = call_ids(request);
        let reasoning = history::reasoning_pin(request)?;
        if previous.is_none() && calls.is_empty() && reasoning.is_none() {
            return Ok(None);
        }
        if caller_scope.is_empty() {
            return Err(missing());
        }
        let entries = self.pending.lock().expect("Dots pending mutex poisoned");
        let entry = if let Some(id) = previous {
            entries.get(id)
        } else {
            entries.values().find(|entry| {
                (!calls.is_empty()
                    && entry
                        .session
                        .events
                        .calls
                        .iter()
                        .any(|call| calls.contains(&call.call_id.as_str())))
                    || (calls.is_empty()
                        && reasoning.is_some_and(|digest| {
                            entry.binding.caller == caller_scope
                                && entry.session.history.contains(&digest)
                        }))
            })
        }
        .ok_or_else(missing)?;
        if entry.binding.caller != caller_scope
            || entry.expires <= Instant::now()
            || (!calls.is_empty()
                && calls.iter().any(|id| {
                    !entry
                        .session
                        .events
                        .calls
                        .iter()
                        .any(|call| call.call_id == *id)
                }))
        {
            return Err(missing());
        }
        Ok(Some(entry.binding.pin.clone()))
    }

    pub(super) fn acquire(&self) -> Result<OwnedSemaphorePermit, GatewayError> {
        if let Ok(permit) = self.slots.clone().try_acquire_owned() {
            return Ok(permit);
        }
        self.acquire_after_contention()
    }

    pub(super) fn acquire_after_contention(&self) -> Result<OwnedSemaphorePermit, GatewayError> {
        // An idle completed cache entry must not monopolize all active capacity.
        let mut entries = self.pending.lock().expect("Dots pending mutex poisoned");
        // A running request may have released capacity while we waited for this lock.
        if let Ok(permit) = self.slots.clone().try_acquire_owned() {
            return Ok(permit);
        }
        let oldest = entries
            .iter()
            .filter(|(_, entry)| entry.session.events.complete)
            .min_by_key(|(_, entry)| entry.expires)
            .map(|(key, _)| key.clone());
        if let Some(key) = oldest {
            // Transfer ownership without exposing a free slot to racing cold starts.
            return Ok(entries
                .remove(&key)
                .expect("selected completed entry")
                .session
                .permit
                .take()
                .expect("cached session owns capacity"));
        }
        self.slots.clone().try_acquire_owned().map_err(|_| {
            let mut error = invalid("dots_capacity", "Dots 活跃线程已达上限。");
            error.http_status = Some(429);
            error
        })
    }

    pub(super) fn claim(
        &self,
        binding: &Binding,
        prepared: &Prepared,
        request: &CanonicalRelayRequest,
    ) -> Result<Option<Session>, GatewayError> {
        let incoming = history::fingerprint(&prepared.history)?;
        // A child may share the exact parent prefix. Its delegation is a
        // separate cloud thread, not an implicit continuation of that parent.
        if binding.caller.is_empty() || prepared.starts_agent_task {
            return if prepared.replays_reasoning {
                Err(missing())
            } else {
                Ok(None)
            };
        }
        let results: HashMap<&str, bool> = prepared
            .tool_results
            .iter()
            .map(|r| (r.call_id.as_str(), r.custom))
            .collect();
        let mut entries = self.pending.lock().expect("Dots pending mutex poisoned");
        let previous = request.previous_response_id.as_deref();
        let key = if let Some(id) = previous {
            Some(id.to_owned())
        } else if !results.is_empty() {
            entries.iter().find_map(|(key, entry)| {
                (entry.binding.key == binding.key
                    && entry
                        .session
                        .events
                        .calls
                        .iter()
                        .any(|c| results.contains_key(c.call_id.as_str())))
                .then(|| key.clone())
            })
        } else {
            entries
                .iter()
                .filter(|(_, entry)| {
                    entry.binding.key == binding.key
                        && entry.signature == prepared.signature
                        && entry.session.events.complete
                        && entry.session.full_history
                        && entry.expires > Instant::now()
                        && incoming.len() == entry.session.history.len() + 1
                        && incoming.starts_with(&entry.session.history)
                })
                .max_by_key(|(_, entry)| entry.expires)
                .map(|(key, _)| key.clone())
        };
        let Some(key) = key else {
            return if !results.is_empty() || prepared.replays_reasoning {
                Err(missing())
            } else {
                Ok(None)
            };
        };
        let entry = entries.get(&key).ok_or_else(missing)?;
        if entry.binding.key != binding.key
            || entry.signature != prepared.signature
            || entry.expires <= Instant::now()
        {
            return Err(missing());
        }
        let tool_count = prepared.tool_results.len();
        if !results.is_empty() {
            if entry.session.events.complete
                || results.len() != tool_count
                || results.len() != entry.session.events.calls.len()
                || entry
                    .session
                    .events
                    .calls
                    .iter()
                    .any(|c| results.get(c.call_id.as_str()) != Some(&c.custom))
            {
                return Err(conflict(
                    "dots_tool_results_mismatch",
                    "Dots 续轮必须提交完整且唯一工具结果组。",
                ));
            }
        } else if !entry.session.events.complete {
            return Err(conflict(
                "dots_tool_results_required",
                "Dots 当前响应仍在等待工具结果。",
            ));
        } else if !entry.session.events.has_turn_capacity() {
            return Err(conflict(
                "dots_turn_limit",
                "Dots 会话已达回合上限；请显式开始新会话，未自动重放。",
            ));
        }
        let tail_count = if tool_count > 0 { tool_count } else { 1 };
        if incoming.len() != tail_count
            && (!entry.session.full_history
                || incoming.len() != entry.session.history.len() + tail_count
                || !incoming.starts_with(&entry.session.history))
        {
            return Err(invalid(
                "dots_history_mismatch",
                "Dots 续轮历史与最新线程不一致。",
            ));
        }
        let mut session = entries.remove(&key).expect("validated entry").session;
        if session.full_history && session.history.len() + tail_count <= history::MAX_MESSAGES {
            history::append(
                &mut session.history,
                &prepared.history[prepared.history.len() - tail_count..],
            )?;
        } else {
            session.full_history = false;
            session.history.clear();
            session.image_replay.clear();
        }
        session.response_id = format!("resp_dots_{}", uuid::Uuid::new_v4().simple());
        Ok(Some(session))
    }

    pub(super) fn park(&self, binding: Binding, signature: String, mut session: Session) {
        if binding.caller.is_empty() {
            return;
        }
        session.wire.take();
        session.events.discard_response_body();
        let key = session.response_id.clone();
        let ttl = if session.events.complete {
            READY_TTL
        } else {
            PENDING_TTL
        };
        let expires = Instant::now() + ttl;
        let pending = Arc::downgrade(&self.pending);
        let timer_key = key.clone();
        let timer = ExpiryTimer(tokio::spawn(async move {
            tokio::time::sleep_until(expires).await;
            if let Some(pending) = pending.upgrade() {
                pending
                    .lock()
                    .expect("Dots pending mutex poisoned")
                    .remove(&timer_key);
            }
        }));
        self.pending
            .lock()
            .expect("Dots pending mutex poisoned")
            .insert(
                key,
                Pending {
                    binding,
                    signature,
                    expires,
                    session,
                    _timer: timer,
                },
            );
    }
}
