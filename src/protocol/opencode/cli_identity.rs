//! OpenCode CLI wire identity: one header envelope for every entrance (OpenCode CLI via Gateway,
//! Codex via Gateway) so the official Console/Go endpoints receive what the CLI sends directly.
//!
//! Reference: `packages/core/src/session/model-request.ts` (`@opencode/cli` 2.4.x) sets
//! `User-Agent: opencode/<channel>/<version>/<name>`, `x-opencode-{client,project,session,
//! session-id}`, `x-session-{affinity,id}` and derives `promptCacheKey` from the affinity session.
//! Bun then emits user headers in byte order followed by a fixed tail (Connection, Accept, Host,
//! Accept-Encoding, Content-Length). Credentials stay the account's own key; this never supplies
//! anonymous or free-tier client markers.
use super::*;
use crate::http::request_headers::opencode_session as ctx_keys;
use rquest::header::{HeaderMap, HeaderName, HeaderValue, OrigHeaderMap};
use serde_json::Value;

pub const CLI_CHANNEL: &str = "latest";
pub const CLI_VERSION: &str = "2.4.2";
pub const CLI_NAME: &str = "cli";
pub const DEFAULT_PROJECT: &str = "global";
pub const ACCEPT: &str = "*/*";
pub const ACCEPT_ENCODING: &str = "gzip, deflate, br, zstd";
/// Bun's fixed request tail, appended after the sorted user headers.
const TAIL: [&str; 5] = [
    "Connection",
    "Accept",
    "Host",
    "Accept-Encoding",
    "Content-Length",
];
/// Bun writes these well-known names in canonical case; every other name stays lowercase.
const CANONICAL: [&str; 3] = ["Authorization", "Content-Type", "User-Agent"];

pub fn default_user_agent() -> String {
    format!("opencode/{CLI_CHANNEL}/{CLI_VERSION}/{CLI_NAME}")
}

/// Per-request identity resolved once so headers and body cache keys always agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub user_agent: String,
    pub client: String,
    pub project: String,
    pub affinity: String,
    pub session_id: String,
    pub parent: Option<String>,
    pub b3: String,
    pub traceparent: String,
    pub anthropic_beta: Option<String>,
}

impl Identity {
    pub fn resolve(plan: &RequestPlan, context: Option<&HashMap<String, String>>) -> Self {
        let get = |key: &str| context.and_then(|map| map.get(key)).cloned();
        let affinity = get(ctx_keys::CONTEXT)
            .filter(|v| ctx_keys::valid_session_id(v))
            .or_else(|| metadata_session(plan).map(|hint| ctx_keys::affinity_for(&hint)))
            .unwrap_or_else(ctx_keys::fresh_session_id);
        let (b3, traceparent) = match (get(ctx_keys::B3), get(ctx_keys::TRACEPARENT)) {
            (Some(b3), Some(tp)) => (b3, tp),
            _ => fresh_trace(),
        };
        Self {
            user_agent: get(ctx_keys::USER_AGENT).unwrap_or_else(default_user_agent),
            client: get(ctx_keys::CLIENT).unwrap_or_else(|| CLI_NAME.into()),
            project: get(ctx_keys::PROJECT).unwrap_or_else(|| DEFAULT_PROJECT.into()),
            session_id: get(ctx_keys::SESSION_ID).unwrap_or_else(|| affinity.clone()),
            parent: get(ctx_keys::PARENT),
            affinity,
            b3,
            traceparent,
            anthropic_beta: get(ctx_keys::ANTHROPIC_BETA),
        }
    }

    /// CLI rule: `ses_<64 hex>` affinities drop the prefix, everything else is used verbatim.
    pub fn prompt_cache_key(&self) -> &str {
        let hex = self.affinity.strip_prefix("ses_").unwrap_or_default();
        if hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            hex
        } else {
            &self.affinity
        }
    }
}

fn metadata_session(plan: &RequestPlan) -> Option<String> {
    let meta = plan.body.as_ref()?.get("metadata")?;
    ["root_session_id", "session_id"]
        .into_iter()
        .find_map(|key| meta.get(key)?.as_str())
        .map(str::trim)
        .filter(|v| ctx_keys::valid_session_id(v))
        .map(str::to_owned)
}

/// `b3: <32>-<16>-1-<16>` and `traceparent: 00-<32>-<16>-01`, matching the CLI's tracer widths.
pub fn fresh_trace() -> (String, String) {
    let trace = uuid::Uuid::new_v4().simple().to_string();
    let span = &uuid::Uuid::new_v4().simple().to_string()[..16];
    let parent = &uuid::Uuid::new_v4().simple().to_string()[..16];
    (
        format!("{trace}-{span}-1-{parent}"),
        format!("00-{trace}-{span}-01"),
    )
}

fn put(headers: &mut HeaderMap, name: &'static str, value: &str) -> Result<(), GatewayError> {
    let value = HeaderValue::from_str(value).map_err(|_| invalid())?;
    headers.insert(HeaderName::from_static(name), value);
    Ok(())
}

fn secret(headers: &mut HeaderMap, name: &'static str, value: &str) -> Result<(), GatewayError> {
    let mut value = HeaderValue::from_str(value).map_err(|_| invalid())?;
    value.set_sensitive(true);
    headers.insert(HeaderName::from_static(name), value);
    Ok(())
}

/// Replace every header with the CLI envelope for this endpoint; nothing from the inbound client
/// or the shared client defaults survives except values captured and validated as CLI identity.
pub fn apply(
    headers: &mut HeaderMap,
    identity: &Identity,
    endpoint: EndpointKind,
    api_key: &str,
) -> Result<(), GatewayError> {
    headers.clear();
    if endpoint == EndpointKind::Messages {
        // The CLI's Anthropic route authenticates with `x-api-key` only.
        secret(headers, "x-api-key", api_key)?;
        put(headers, "anthropic-version", ANTHROPIC_VERSION)?;
        if let Some(beta) = identity.anthropic_beta.as_deref() {
            put(headers, "anthropic-beta", beta)?;
        }
    } else {
        secret(headers, "authorization", &format!("Bearer {api_key}"))?;
    }
    put(headers, "content-type", "application/json")?;
    put(headers, "user-agent", &identity.user_agent)?;
    put(headers, "b3", &identity.b3)?;
    put(headers, "traceparent", &identity.traceparent)?;
    put(headers, "x-opencode-client", &identity.client)?;
    put(headers, "x-opencode-project", &identity.project)?;
    if endpoint != EndpointKind::Embeddings {
        put(headers, "x-opencode-session", &identity.affinity)?;
        put(headers, "x-opencode-session-id", &identity.session_id)?;
        put(headers, "x-session-affinity", &identity.affinity)?;
        put(headers, "x-session-id", &identity.affinity)?;
        if let Some(parent) = identity.parent.as_deref() {
            put(headers, "x-opencode-parent-session-id", parent)?;
            put(headers, "x-parent-session-id", parent)?;
        }
    }
    put(headers, "connection", "keep-alive")?;
    put(headers, "accept", ACCEPT)?;
    put(headers, "accept-encoding", ACCEPT_ENCODING)
}

/// Align identity-bearing body fields with the CLI encoder. Returns `None` when already aligned
/// so the common path never clones a large body.
pub fn align_body(endpoint: EndpointKind, identity: &Identity, body: &Value) -> Option<Value> {
    if endpoint != EndpointKind::Responses || !body.is_object() {
        return None;
    }
    let key = identity.prompt_cache_key();
    let aligned = body["prompt_cache_key"].as_str() == Some(key) && body["store"] == false;
    if aligned {
        return None;
    }
    let mut body = body.clone();
    body["prompt_cache_key"] = Value::String(key.to_owned());
    body["store"] = Value::Bool(false);
    Some(body)
}

/// Wire names in Bun order: sorted user headers (canonical-case names sort before lowercase),
/// then the fixed transport tail. Repeated values are preserved.
pub fn wire_names(headers: &HeaderMap) -> Vec<String> {
    let mut user: Vec<String> = headers
        .keys()
        .map(HeaderName::as_str)
        .filter(|name| !TAIL.iter().any(|tail| tail.eq_ignore_ascii_case(name)))
        .map(|name| {
            CANONICAL
                .iter()
                .find(|known| known.eq_ignore_ascii_case(name))
                .map_or_else(|| name.to_owned(), |known| (*known).to_owned())
        })
        .collect();
    user.sort_unstable();
    user.dedup();
    user.extend(TAIL.iter().map(|name| (*name).to_owned()));
    user
}

pub fn order(headers: HeaderMap) -> (HeaderMap, OrigHeaderMap) {
    let mut ordered = HeaderMap::with_capacity(headers.len());
    let mut original = OrigHeaderMap::new();
    for name in wire_names(&headers) {
        if let Ok(key) = HeaderName::from_bytes(name.as_bytes()) {
            for value in headers.get_all(&key) {
                ordered.append(key.clone(), value.clone());
            }
        }
        original.insert(name);
    }
    (ordered, original)
}

#[cfg(test)]
#[path = "cli_identity_tests.rs"]
mod tests;
