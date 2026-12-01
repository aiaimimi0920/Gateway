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
        wire: Option<&crate::protocol::codex_wire::NativeRequestWire>,
    ) -> Result<Option<Self>, GatewayError> {
        // HTTP rejections say nothing about compact or WebSocket operations.
        if wire.is_some_and(|wire| wire.compact || wire.websocket.is_some()) {
            return Ok(None);
        }
        let mut hash = Sha256::new();
        for part in [
            provider,
            payload.base_url.trim_end_matches('/'),
            payload.responses_path.as_deref().unwrap_or(""),
            model,
            wire.and_then(|wire| wire.query.as_deref()).unwrap_or(""),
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
        Ok(Some(Self {
            key,
            learned: Cell::new(known),
            offer: Default::default(),
            retry: Cell::new(false),
        }))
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

/// Native HTTP can append the caller's query after preparing the JSON plan.
pub(crate) fn bind_native_target(url: &url::Url) {
    let _ = ACTIVE.try_with(|s| {
        if let Some((target, _, _)) = s.offer.borrow_mut().as_mut() {
            url.as_str().clone_into(target);
        }
    });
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
        if target != url || !rejected(error, &indices) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::codex_wire::NativeRequestWire;
    use serde_json::json;

    #[tokio::test]
    async fn responses_search_learning_http_cache_never_adapts_websocket_or_other_query() {
        let payload = serde_json::from_value(
            json!({"adapter":"openai_compatible","base_url":"https://example.invalid","api_key":"fixture","execution_mode":"direct_http"}),
        )
        .unwrap();
        let mut wire = NativeRequestWire {
            native_session: None,
            compact: false,
            websocket: None,
            connection: None,
            body: Default::default(),
            query: Some("backend=a".into()),
            client_request_id: false,
            header_order: vec![],
        };
        let raw =
            json!({"tools":[{"type":"web_search"}],"include":["web_search_call.action.sources"]});
        let scope = |wire: &NativeRequestWire, body: &Value| {
            Scope::new("ws-isolation", &payload, "model", body, Some(wire))
        };
        let url = "https://example.invalid/responses?backend=a";
        Scope::run(scope(&wire, &raw).unwrap(), async {
            prepare(url, &mut raw.clone()).unwrap();
            observe_http(
                url,
                400,
                &GatewayError::bad_request("unsupported_web_search"),
            );
        })
        .await;
        let mut adapted = raw.clone();
        Scope::run(scope(&wire, &raw).unwrap(), async {
            prepare(url, &mut adapted).unwrap();
        })
        .await;
        assert_eq!(adapted["tools"], json!([]));
        assert!(adapted.get("include").is_none());
        let mut forced = raw.clone();
        forced["tool_choice"] = json!({"type":"web_search"});
        assert!(scope(&wire, &forced).is_err());
        wire.query = Some("backend=b".into());
        assert!(scope(&wire, &forced).unwrap().is_some());
        wire.query = Some("backend=a".into());
        wire.websocket = Some(Default::default());
        for original in [raw, forced] {
            let ws = scope(&wire, &original).unwrap();
            assert!(ws.is_none());
            let mut actual = original.clone();
            Scope::run(ws, async { prepare(url, &mut actual).unwrap() }).await;
            assert_eq!(actual, original);
        }
    }
}
