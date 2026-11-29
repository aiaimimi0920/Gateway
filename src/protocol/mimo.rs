//! Billing identity is independent of the selected standard wire format.
use crate::routing::candidate::ProviderAccountPayload;

pub const METERED: &str = "mimo-api";
pub const PLAN: &str = "mimo-token-plan";
pub const METERED_BASE: &str = "https://api.xiaomimimo.com/v1";
pub const PLAN_BASE: &str = "https://token-plan-cn.xiaomimimo.com/v1";
const METERED_MESSAGES: &str = "https://api.xiaomimimo.com/anthropic";
const PLAN_MESSAGES: &str = "https://token-plan-cn.xiaomimimo.com/anthropic";

fn messages_base(url: &str) -> bool {
    matches!(url.trim_end_matches('/'), METERED_MESSAGES | PLAN_MESSAGES)
}

pub fn select_wire(preset: &mut crate::preset::ProviderPreset, url: &str) {
    if base(Some(&preset.id)).is_some() && messages_base(url) {
        preset.adapter = "anthropic_compatible".into();
        preset.chat_completions_path = None;
        preset.messages_path = Some("/v1/messages".into());
        preset.auth_mode = Some("x-api-key".into());
        preset.anthropic_version = Some("2023-06-01".into());
    }
}

pub fn base(preset: Option<&str>) -> Option<&'static str> {
    match preset? {
        METERED => Some(METERED_BASE),
        PLAN => Some(PLAN_BASE),
        _ => None,
    }
}

pub fn product(payload: &ProviderAccountPayload) -> Option<&'static str> {
    match payload.base_url.trim_end_matches('/') {
        METERED_BASE | METERED_MESSAGES => Some(METERED),
        PLAN_BASE | PLAN_MESSAGES => Some(PLAN),
        _ => None,
    }
}

pub fn validate(preset: Option<&str>, payload: &ProviderAccountPayload) -> anyhow::Result<()> {
    if base(preset).is_none() {
        return Ok(());
    }
    let key = &payload.api_key;
    let prefixes: &[&str] = if preset == Some(PLAN) {
        &["tp-", "ttp-"]
    } else {
        &["sk-"]
    };
    let standard_wire = if messages_base(&payload.base_url) {
        payload.adapter == "anthropic_compatible"
            && payload.auth_mode.as_deref() == Some("x-api-key")
            && payload.messages_path.as_deref() == Some("/v1/messages")
            && payload.chat_completions_path.is_none()
    } else {
        payload.adapter == "openai_compatible"
            && payload.auth_mode.as_deref() == Some("bearer")
            && payload.chat_completions_path.as_deref() == Some("/chat/completions")
            && payload.messages_path.is_none()
    };
    anyhow::ensure!(
        product(payload) == preset
            && standard_wire
            && (key.is_empty()
                || (key.bytes().all(|b| b.is_ascii_graphic())
                    && prefixes
                        .iter()
                        .any(|p| key.strip_prefix(p).is_some_and(|s| !s.is_empty()))))
            && payload.responses_path.is_none()
            && payload.auth_token.is_none()
            && payload.auth_header_name.is_none()
            && payload.headers.is_empty()
            && payload.session_auth.is_none()
            && payload.discovered_protocols.is_empty(),
        "MiMo requires a matching product Key, official endpoint and standard adapter"
    );
    Ok(())
}

pub fn has_plan(candidates: &[crate::routing::candidate::RouteCandidate]) -> bool {
    candidates.iter().any(|c| product(&c.payload) == Some(PLAN))
}

pub fn not_metered(candidate: &crate::routing::candidate::RouteCandidate) -> bool {
    product(&candidate.payload) != Some(METERED)
}
