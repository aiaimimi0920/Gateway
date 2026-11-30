//! Carry bounded OpenCode identity privately through routing and retries without leaking it to
//! unrelated providers. A genuine OpenCode CLI entrance keeps its own identifiers verbatim; any
//! other client (for example Codex) gets a stable affinity derived from its conversation hint.
use super::{HeaderMap, PipelineContext};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};

/// Every private key shares this prefix and is treated as an internal gateway header.
pub(crate) const PREFIX: &str = "x-gateway-opencode-";
pub(crate) const CONTEXT: &str = "x-gateway-opencode-session";
pub(crate) const SESSION_ID: &str = "x-gateway-opencode-session-id";
pub(crate) const PARENT: &str = "x-gateway-opencode-parent";
pub(crate) const USER_AGENT: &str = "x-gateway-opencode-ua";
pub(crate) const CLIENT: &str = "x-gateway-opencode-client";
pub(crate) const PROJECT: &str = "x-gateway-opencode-project";
pub(crate) const B3: &str = "x-gateway-opencode-b3";
pub(crate) const TRACEPARENT: &str = "x-gateway-opencode-traceparent";
pub(crate) const ANTHROPIC_BETA: &str = "x-gateway-opencode-anthropic-beta";

pub(crate) fn valid_session_id(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b',' | b';'))
}

fn token(value: &str, max: usize, extra: &[u8]) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
}

fn hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `opencode/<channel>/<version>/<name>` where `<name>` must equal `x-opencode-client`.
fn cli_user_agent(ua: &str, client: &str) -> bool {
    let mut parts = ua.split('/');
    parts.next() == Some("opencode")
        && parts.clone().count() == 3
        && parts.clone().all(|p| token(p, 32, b"._+-"))
        && parts.last() == Some(client)
}

fn valid_b3(value: &str) -> bool {
    let p: Vec<_> = value.split('-').collect();
    p.len() == 4 && hex(p[0], 32) && hex(p[1], 16) && p[2] == "1" && hex(p[3], 16)
}

fn valid_traceparent(value: &str) -> bool {
    let p: Vec<_> = value.split('-').collect();
    p.len() == 4 && p[0] == "00" && hex(p[1], 32) && hex(p[2], 16) && hex(p[3], 2)
}

/// Stable per-conversation affinity for non-CLI clients. Hashing keeps the downstream
/// conversation label (which may embed account data) out of the upstream request.
pub(crate) fn affinity_for(hint: &str) -> String {
    let digest = Sha256::digest(format!("opencode-cli-affinity:v1\n{}", hint.trim()));
    format!("ses_{}", hex::encode(digest))
}

/// CLI `Identifier.descending()` shape: 12 hex of `!(ms * 0x1000 + counter)` + 14 base62.
pub(crate) fn fresh_session_id() -> String {
    static LAST: AtomicU64 = AtomicU64::new(0);
    const BASE62: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    // Monotonic per-millisecond counter without a lock; collisions only shift the counter.
    let value = LAST
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |prev| {
            Some((ms * 0x1000 + 1).max(prev + 1))
        })
        .map_or(ms * 0x1000 + 1, |prev| (ms * 0x1000 + 1).max(prev + 1));
    let time = format!("{:012x}", !value & 0xffff_ffff_ffff);
    let random: String = uuid::Uuid::new_v4()
        .as_bytes()
        .iter()
        .take(14)
        .map(|b| char::from(BASE62[usize::from(*b) % 62]))
        .collect();
    format!("ses_{time}{random}")
}

fn single<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    (headers.get_all(name).iter().count() == 1)
        .then(|| headers.get(name))
        .flatten()
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
}

/// Capture the CLI envelope only when the entrance proves to be the OpenCode CLI.
fn capture_cli(ctx: &mut PipelineContext, headers: &HeaderMap) -> bool {
    let (Some(ua), Some(client)) = (
        single(headers, "user-agent"),
        single(headers, "x-opencode-client"),
    ) else {
        return false;
    };
    if !token(client, 32, b"-_") || !cli_user_agent(ua, client) {
        return false;
    }
    let mut keep = |key: &str, value: Option<&str>, ok: fn(&str) -> bool| {
        if let Some(value) = value.filter(|v| ok(v)) {
            ctx.request_headers.insert(key.into(), value.into());
        }
    };
    keep(USER_AGENT, Some(ua), |_| true);
    keep(CLIENT, Some(client), |_| true);
    keep(PROJECT, single(headers, "x-opencode-project"), |v| {
        token(v, 128, b"-_")
    });
    keep(
        SESSION_ID,
        single(headers, "x-opencode-session-id"),
        valid_session_id,
    );
    keep(
        PARENT,
        single(headers, "x-opencode-parent-session-id"),
        valid_session_id,
    );
    keep(ANTHROPIC_BETA, single(headers, "anthropic-beta"), |v| {
        token(v, 512, b"-_.,")
    });
    let (b3, tp) = (single(headers, "b3"), single(headers, "traceparent"));
    if b3.is_some_and(valid_b3) && tp.is_some_and(valid_traceparent) {
        keep(B3, b3, |_| true);
        keep(TRACEPARENT, tp, |_| true);
    }
    true
}

pub(super) fn capture(ctx: &mut PipelineContext, headers: &HeaderMap) {
    let cli = capture_cli(ctx, headers);
    // An explicit OpenCode session (CLI or an integrator that chose it) is kept verbatim.
    let explicit = single(headers, "x-opencode-session")
        .filter(|v| valid_session_id(v))
        .map(str::to_owned);
    let hinted = || {
        [
            "session-id",
            "session_id",
            "x-session-id",
            "x-session-affinity",
            "x-http-session-id",
        ]
        .into_iter()
        .find_map(|name| ctx.client_session_hints.get(name))
        .filter(|v| valid_session_id(v))
        .cloned()
        .or_else(|| {
            let meta = ctx.canonical_req.metadata.as_ref()?;
            ["root_session_id", "session_id"]
                .into_iter()
                .find_map(|key| meta.get(key)?.as_str())
                .map(str::trim)
                .filter(|v| valid_session_id(v))
                .map(str::to_owned)
        })
        .or_else(|| {
            // Codex sends its conversation id as the Responses prompt cache key.
            ctx.canonical_req.raw_body["prompt_cache_key"]
                .as_str()
                .map(str::trim)
                .filter(|v| valid_session_id(v))
                .map(str::to_owned)
        })
    };
    let affinity = match explicit {
        Some(session) => Some(session),
        // A CLI entrance without a session header still uses the CLI's own session id.
        None if cli => ctx.request_headers.get(SESSION_ID).cloned(),
        None => None,
    }
    .or_else(|| hinted().map(|hint| affinity_for(&hint)));
    if let Some(session) = affinity {
        ctx.request_headers.insert(CONTEXT.into(), session);
    }
}

#[cfg(test)]
#[path = "opencode_session_tests.rs"]
mod tests;
