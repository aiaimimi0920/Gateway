//! Negative capability learned only from a pre-handoff HTTP refusal of an actual offer.
//! The cache contains hashes and expirations only; the retry latch is local to this candidate.
mod tools;
use crate::{error::GatewayError, routing::candidate::ProviderAccountPayload};
use parking_lot::Mutex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::LazyLock,
    time::{Duration, Instant},
};

type Key = [u8; 32];
const CAP: usize = 1024;
const TTL: Duration = Duration::from_secs(24 * 3600);
static REJECTED: LazyLock<Mutex<HashMap<Key, Instant>>> = LazyLock::new(Default::default);

fn remember(key: Key) {
    let mut cache = REJECTED.lock();
    let now = Instant::now();
    cache.retain(|_, until| *until > now);
    if cache.len() >= CAP && !cache.contains_key(&key) {
        if let Some(oldest) = cache
            .iter()
            .min_by_key(|(_, until)| **until)
            .map(|(k, _)| *k)
        {
            cache.remove(&oldest);
        }
    }
    cache.insert(key, now + TTL);
}

pub(crate) struct Scope {
    key: Key,
    learned: Cell<bool>,
    // A response to authentication, a redirected endpoint, or a different tool is not proof.
    offer: RefCell<Option<(String, Vec<usize>, bool)>>,
    retry: Cell<bool>,
}
tokio::task_local! { static ACTIVE: Scope; }

impl Scope {
    pub(crate) fn new(
        provider: &str,
        payload: &ProviderAccountPayload,
        model: &str,
        raw: &Value,
    ) -> Result<Self, GatewayError> {
        let mut hash = Sha256::new();
        for part in [
            provider,
            payload.base_url.trim_end_matches('/'),
            payload.responses_path.as_deref().unwrap_or(""),
            model,
        ] {
            hash.update(part.len().to_le_bytes());
            hash.update(part.as_bytes());
        }
        let key = hash.finalize().into();
        let known = REJECTED
            .lock()
            .get(&key)
            .is_some_and(|until| *until > Instant::now());
        if known {
            tools::validate(raw)?;
        } // before counting an upstream send
        Ok(Self {
            key,
            learned: Cell::new(known),
            offer: Default::default(),
            retry: Cell::new(false),
        })
    }
    pub(crate) async fn run<F: std::future::Future>(scope: Option<Self>, send: F) -> F::Output {
        match scope {
            Some(s) => ACTIVE.scope(s, send).await,
            None => send.await,
        }
    }
}

pub(crate) fn prepare(url: &str, body: &mut Value) -> Result<(), GatewayError> {
    ACTIVE
        .try_with(|s| {
            s.offer.take();
            if s.learned.get() {
                return tools::adapt_search(body);
            }
            if let Some(tools) = body["tools"].as_array() {
                let indices: Vec<_> = tools
                    .iter()
                    .enumerate()
                    .filter_map(|(i, t)| tools::search(t).then_some(i))
                    .collect();
                if !indices.is_empty() {
                    s.offer.replace(Some((
                        url.to_owned(),
                        indices,
                        tools::validate(body).is_ok(),
                    )));
                }
            }
            Ok(())
        })
        .unwrap_or(Ok(()))
}

fn rejected(error: &GatewayError, indices: &[usize]) -> bool {
    if error.code.as_deref() == Some("unsupported_web_search")
        || error.message.trim() == "unsupported_web_search"
    {
        return true;
    }
    let message = error
        .message
        .strip_prefix("Failed to deserialize the JSON body into the target type: ")
        .unwrap_or(&error.message);
    let Some((index, tail)) = message
        .strip_prefix("tools[")
        .and_then(|s| s.split_once("].type: "))
    else {
        return false;
    };
    index.parse::<usize>().is_ok_and(|i| indices.contains(&i))
        && tail.starts_with("unknown variant `web_search`, expected ")
}

/// Called only while consuming a real unsuccessful HTTP response, not on an SSE/WS error event.
pub(crate) fn observe_http(url: &str, status: u16, error: &GatewayError) {
    if status != 400 {
        return;
    }
    let _ = ACTIVE.try_with(|s| {
        let Some((target, indices, optional)) = s.offer.take() else {
            return;
        };
        if target.split('?').next() != url.split('?').next() || !rejected(error, &indices) {
            return;
        }
        remember(s.key);
        s.learned.set(true); // never rely on shared-cache retention for the immediate resend
        s.retry.set(optional);
    });
}

pub(crate) fn take_retry(error: &GatewayError) -> bool {
    error.http_status == Some(400)
        && error.native_transport.is_none()
        && ACTIVE.try_with(|s| s.retry.replace(false)).unwrap_or(false)
}
