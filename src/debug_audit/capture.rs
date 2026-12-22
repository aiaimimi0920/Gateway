use super::*;
use crate::{pipeline::PipelineContext, routing::candidate::RouteCandidate};
use axum::http::{HeaderMap, Uri};
use bytes::Bytes;
use parking_lot::Mutex;

tokio::task_local! { static TRACE: Option<Trace>; }
pub(crate) fn current() -> Option<Trace> {
    TRACE.try_with(Clone::clone).ok().flatten().filter(|t| {
        t.0.record.lock().as_ref().is_some_and(|r| {
            (!r.matched || !r.issues.contains(&"capture_budget_exhausted"))
                && r.generation == t.0.hub.generation.load(Ordering::Acquire)
        })
    })
}
pub(crate) fn scope<F: std::future::Future>(
    trace: Option<Trace>,
    future: F,
) -> impl std::future::Future<Output = F::Output> {
    TRACE.scope(trace, future)
}

#[derive(Clone)]
pub(crate) struct Trace(Arc<Owner>);
struct Owner {
    hub: Arc<Hub>,
    record: Mutex<Option<Record>>,
}
pub(super) struct Record {
    pub generation: u64,
    pub at: i64,
    pub id: String,
    pub meta: Value,
    pub events: Vec<Event>,
    pub issues: Vec<&'static str>,
    pub session: String,
    pub key: String,
    pub settings: Arc<Settings>,
    matched: bool,
    provider_match: bool,
    budget: Arc<Semaphore>,
    charged: usize,
    _job: tokio::sync::OwnedSemaphorePermit,
}
pub(super) struct Event {
    pub stage: &'static str,
    pub at: i64,
    pub meta: Value,
    pub bytes: Bytes,
}
impl Drop for Record {
    fn drop(&mut self) {
        self.budget.add_permits(self.charged);
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        let Some(record) = self.record.get_mut().take() else {
            return;
        };
        if !record.matched
            || !record.provider_match
            || record.generation != self.hub.generation.load(Ordering::Acquire)
        {
            return;
        }
        if self
            .hub
            .tx
            .get()
            .is_none_or(|tx| tx.try_send(record).is_err())
        {
            self.hub.fail("queue_full_or_closed");
        }
    }
}
impl Record {
    fn push(&mut self, stage: &'static str, meta: Value, bytes: Bytes) -> bool {
        let metadata = if meta.is_null() {
            0
        } else {
            serde_json::to_vec(&meta).map_or(usize::MAX, |v| v.len().saturating_mul(2))
        };
        let charge = bytes.len().saturating_add(512).saturating_add(metadata);
        if self.charged.saturating_add(charge) > 64 << 20 || self.events.len() >= 65536 {
            return false;
        }
        let Ok(permit) = self.budget.try_acquire_many(charge as u32) else {
            return false;
        };
        permit.forget();
        self.charged += charge;
        self.events.push(Event {
            stage,
            at: now(),
            meta,
            bytes,
        });
        true
    }
}
fn matches(filter: &str, value: &str) -> bool {
    filter.is_empty() || filter == value
}
pub(crate) fn bind(ctx: &PipelineContext) {
    let Some(t) = current() else { return };
    let (Some(id), Some(session)) = (&ctx.request_audit_id, &ctx.session) else {
        return;
    };
    let mut lock = t.0.record.lock();
    let Some(r) = lock.as_mut() else { return };
    if !r.id.is_empty() {
        return;
    }
    let key = session
        .access_key_id
        .as_ref()
        .or(session.api_key_id.as_ref())
        .or(session.user_credential_id.as_ref())
        .cloned()
        .unwrap_or_default();
    if r.session.is_empty() {
        r.session = ctx
            .canonical_req
            .explicit_session_key
            .clone()
            .unwrap_or_default();
    }
    let model = ctx
        .pre_mapped_from_model
        .as_deref()
        .or(ctx.canonical_req.requested_model.as_deref())
        .unwrap_or_default();
    if !matches(&r.settings.key_id, &key)
        || !matches(&r.settings.session, &r.session)
        || !matches(&r.settings.model, model)
    {
        *lock = None;
        return;
    }
    r.id = id.clone();
    r.matched = true;
    r.key = key;
    r.meta["traceId"] = json!(ctx.req_id.to_string());
    r.meta["model"] = json!(model);
    r.meta["stream"] = json!(ctx.stream);
    r.meta["session"] = json!((!r.session.is_empty()).then(|| t.tag(r.session.as_bytes())));
    r.meta["keyId"] = json!(r.key);
}
pub(crate) fn candidate(c: &RouteCandidate, model: &str) {
    let Some(t) = current() else { return };
    t.provider(&c.provider_account_id, &c.adapter);
    let account = c
        .provider_credential_id
        .as_deref()
        .or(c.payload.credential_id.as_deref())
        .unwrap_or(&c.provider_account_id);
    t.event("route", json!({
        "provider":c.provider_account_id, "adapter":c.adapter, "account":t.tag(account.as_bytes()),
        "model":model, "protocol":c.protocol_family, "profile":c.protocol_profile,
        "mode":format!("{:?}",c.resolved_execution_mode), "fallbackHop":c.model_fallback_hop
    }), Bytes::new());
}
impl Trace {
    // Limit transient serialization even before the final non-blocking budget claim.
    pub(super) fn remaining(&self) -> usize {
        self.0.record.lock().as_ref().map_or(0, |r| {
            ((64 << 20) - r.charged)
                .min(r.budget.available_permits())
                .saturating_sub(512)
        })
    }
    pub(super) fn exhausted(&self) {
        self.issue("capture_budget_exhausted");
        self.0.hub.fail("capture_budget_exhausted");
    }
    pub(crate) fn provider(&self, provider: &str, adapter: &str) {
        if let Some(r) = self.0.record.lock().as_mut() {
            r.provider_match |=
                matches(&r.settings.provider, provider) || matches(&r.settings.provider, adapter);
        }
    }
    pub(crate) fn start(
        hub: &Arc<Hub>,
        headers: &HeaderMap,
        uri: &Uri,
        method: &str,
    ) -> Option<Self> {
        let generation = hub.generation.load(Ordering::Acquire);
        let settings = hub.settings.load_full();
        let at = now();
        if !settings.active(at)
            || hub.store.get().is_none()
            || hub.suspended.load(Ordering::Acquire)
        {
            return None;
        }
        let path = uri.path();
        let protocol = if path.contains("/responses") {
            "responses"
        } else if path.contains("/messages") {
            "messages"
        } else if path.contains("/chat/completions") {
            "chat_completions"
        } else if path.contains("/models/") {
            "gemini"
        } else {
            "other"
        };
        if !matches(&settings.protocol, protocol) {
            return None;
        }
        let job = hub
            .jobs
            .clone()
            .try_acquire_owned()
            .map_err(|_| hub.fail("queue_full"))
            .ok()?;
        let session = [
            "session-id",
            "session_id",
            "thread-id",
            "thread_id",
            "x-claude-code-session-id",
            "x-session-id",
        ]
        .into_iter()
        .find_map(|k| headers.get(k)?.to_str().ok())
        .unwrap_or_default()
        .to_owned();
        let record = Record {
            generation,
            at,
            id: String::new(),
            meta: json!({"path":path,"method":method,"protocol":protocol,"at":at}),
            events: vec![],
            issues: vec![],
            session,
            key: String::new(),
            matched: false,
            provider_match: settings.provider.is_empty(),
            settings,
            budget: hub.budget.clone(),
            charged: 0,
            _job: job,
        };
        let trace = Self(Arc::new(Owner {
            hub: hub.clone(),
            record: Mutex::new(Some(record)),
        }));
        trace.event("ingress",json!({"headers":trace.headers(headers),"queryTag":uri.query().map(|q|trace.tag(q.as_bytes()))}),Bytes::new());
        Some(trace)
    }
    pub(crate) fn tag(&self, bytes: &[u8]) -> String {
        self.0
            .hub
            .store
            .get()
            .expect("opened before capture")
            .key
            .tag(bytes)
    }
    // No arbitrary headers or query values. Binary/identity/credential values are comparison-only.
    pub(crate) fn headers(&self, headers: &HeaderMap) -> Value {
        Value::Array(
            headers
                .iter()
                .map(|(name, value)| {
                    let k = name.as_str();
                    if matches!(
                        k,
                        "content-type"
                            | "accept"
                            | "content-encoding"
                            | "accept-encoding"
                            | "cache-control"
                            | "anthropic-beta"
                            | "anthropic-version"
                            | "openai-beta"
                            | "user-agent"
                            | "x-stainless-retry-count"
                            | "x-goog-api-client"
                    ) {
                        if let Ok(v) = value.to_str() {
                            return json!([k, v]);
                        }
                    }
                    json!([k, self.tag(value.as_bytes())])
                })
                .collect(),
        )
    }
    pub(super) fn status(&self, stage: &'static str, code: u16, headers: &HeaderMap) {
        self.event(
            "status",
            json!({"for":stage,"code":code,"headers":self.headers(headers)}),
            Bytes::new(),
        );
    }
    pub(crate) fn issue(&self, reason: &'static str) {
        if let Some(r) = self.0.record.lock().as_mut() {
            if !r.issues.contains(&reason) {
                r.issues.push(reason);
            }
        }
    }
    pub(crate) fn data(&self, stage: &'static str, data: Bytes) {
        self.event(stage, Value::Null, data);
    }
    pub(crate) fn event(&self, stage: &'static str, meta: Value, data: Bytes) {
        let mut lock = self.0.record.lock();
        let Some(r) = lock.as_mut() else { return };
        if r.generation != self.0.hub.generation.load(Ordering::Acquire) {
            *lock = None;
            return;
        }
        if r.issues.contains(&"capture_budget_exhausted") {
            return;
        }
        if !r.push(stage, meta, data) {
            r.issues.push("capture_budget_exhausted");
            self.0.hub.fail("capture_budget_exhausted");
        }
    }
}
