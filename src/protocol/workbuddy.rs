//! WorkBuddy personal sessions. Region is a credential boundary, not a routing hint.
use crate::{
    error::GatewayError,
    protocol::call_flow::{CallAdapter, FingerprintAdapter, SpecialAdapter},
    routing::{
        candidate::{ProviderAccountPayload, ProviderExecutionMode},
        config::ProviderConfigYaml,
    },
};
use rquest::header::{HeaderMap, HeaderValue};
use serde::Deserialize;

pub(crate) mod login;
mod request;
mod response;
mod runtime;
pub(crate) use request::plan;
pub(crate) use runtime::{execute, stream};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Region {
    Cn,
    Global,
}
pub const REGIONS: [Region; 2] = [Region::Cn, Region::Global];
impl Region {
    pub fn id(self) -> &'static str {
        match self {
            Self::Cn => "workbuddy-cn",
            Self::Global => "workbuddy-global",
        }
    }
    pub fn auth(self) -> &'static str {
        match self {
            Self::Cn => "workbuddy_cn_session",
            Self::Global => "workbuddy_global_session",
        }
    }
    pub fn base(self) -> &'static str {
        match self {
            Self::Cn => "https://www.workbuddy.cn/v2",
            Self::Global => "https://www.workbuddy.ai/v2",
        }
    }
    pub fn source(self) -> &'static str {
        match self {
            Self::Cn => "https://www.workbuddy.cn/v3/config",
            Self::Global => "https://www.workbuddy.ai/v3/config",
        }
    }
    pub fn preset(name: Option<&str>) -> Option<Self> {
        REGIONS.into_iter().find(|r| Some(r.id()) == name)
    }
}

pub fn region(payload: &ProviderAccountPayload) -> Option<Region> {
    REGIONS
        .into_iter()
        .find(|r| Some(r.auth()) == payload.auth_mode.as_deref())
}

pub(crate) fn invalid() -> GatewayError {
    GatewayError::bad_request(
        "WorkBuddy requires the selected region's personal session JSON and fixed Chat endpoint.",
    )
    .with_code("invalid_workbuddy_session")
}

// Only the minimum account material may enter the sealed API-key slot. In particular,
// do not store exported refresh tokens or ever use the entire JSON as an HTTP bearer.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Session {
    realm: Region,
    uid: String,
    #[serde(alias = "access_token")]
    access_token: String,
}
fn session(region: Region, raw: &str) -> Result<Session, GatewayError> {
    if raw.len() > 16384 {
        return Err(invalid());
    }
    let value: Session = serde_json::from_str(raw).map_err(|_| invalid())?;
    if value.realm != region
        || value.uid.is_empty()
        || value.uid.len() > 256
        || !value.uid.bytes().all(|c| c.is_ascii_graphic())
        || value.access_token.is_empty()
        || !value.access_token.bytes().all(|c| c.is_ascii_graphic())
    {
        return Err(invalid());
    }
    Ok(value)
}

pub(crate) fn headers(region: Region, raw: &str) -> Result<HeaderMap, GatewayError> {
    let account = session(region, raw)?;
    let mut headers = HeaderMap::new();
    crate::upstream::apply_workbuddy(&mut headers);
    let mut bearer = HeaderValue::from_str(&format!("Bearer {}", account.access_token))
        .map_err(|_| invalid())?;
    bearer.set_sensitive(true);
    headers.insert("authorization", bearer);
    headers.insert(
        "x-user-id",
        HeaderValue::from_str(&account.uid).map_err(|_| invalid())?,
    );
    headers.insert(
        "x-domain",
        HeaderValue::from_static(match region {
            Region::Cn => "www.workbuddy.cn",
            Region::Global => "www.workbuddy.ai",
        }),
    );
    Ok(headers)
}

pub(crate) fn safe_preview(region: Region, raw: &str, text: &str) -> String {
    let Ok(account) = session(region, raw) else {
        return "[redacted]".into();
    };
    crate::error::sanitize_provider_error_message(
        &text.replace(&account.access_token, "[redacted]"),
    )
    .chars()
    .take(8192)
    .collect()
}

pub(crate) fn validate_declaration(cfg: &ProviderConfigYaml) -> anyhow::Result<()> {
    let Some(region) = Region::preset(cfg.preset.as_deref()) else {
        let reserved =
            |mode: &Option<String>| REGIONS.iter().any(|r| Some(r.auth()) == mode.as_deref());
        anyhow::ensure!(
            !reserved(&cfg.auth_mode) && !cfg.credentials.iter().any(|c| reserved(&c.auth_mode)),
            "WorkBuddy requires an explicit regional preset"
        );
        return Ok(());
    };
    anyhow::ensure!(
        cfg!(feature = "family-openai-compatible-official-api")
            && !cfg.uses_provider_default_account()
            && cfg.api_key.is_empty()
            && cfg.auth_mode.as_deref().is_none_or(|m| m == region.auth())
            && cfg.headers.is_empty()
            && cfg.extra_body.is_empty()
            && cfg.credentials.iter().all(|c| c.refresh_token.is_none()
                && c.discovery.is_none()
                && c.discovery_job.is_none()
                && c.headers.is_empty()
                && c.extra_body.is_empty()
                && c.auth_mode.as_deref().is_none_or(|m| m == region.auth())
                && c.api_key.as_deref().is_some_and(|raw| !raw.is_empty())),
        "Use explicit WorkBuddy accounts without discovery, extra headers or refresh tokens."
    );
    Ok(())
}

pub(crate) fn validate(
    preset: Option<&str>,
    p: &ProviderAccountPayload,
) -> Result<(), GatewayError> {
    let Some(expected) = Region::preset(preset) else {
        return if region(p).is_none() {
            Ok(())
        } else {
            Err(invalid())
        };
    };
    if !cfg!(feature = "family-openai-compatible-official-api")
        || region(p) != Some(expected)
        || p.base_url.trim_end_matches('/') != expected.base()
        || p.adapter != "openai_compatible"
        || p.chat_completions_path.as_deref() != Some("/chat/completions")
        || p.auth_token.is_some()
        || p.auth_header_name.is_some()
        || p.session_auth.is_some()
        || p.keepalive.is_some()
        || !p.headers.is_empty()
        || !p.discovered_protocols.is_empty()
        || p.extra_body.as_ref().is_some_and(|m| !m.is_empty())
        || [
            &p.responses_path,
            &p.messages_path,
            &p.completions_path,
            &p.embeddings_path,
            &p.audio_transcriptions_path,
            &p.audio_speech_path,
            &p.search_path,
            &p.fetch_path,
            &p.research_path,
            &p.balance_path,
        ]
        .iter()
        .any(|path| path.is_some())
        || p.execution_mode
            .is_some_and(|m| m != ProviderExecutionMode::DirectHttp)
        || p.endpoint_execution_modes
            .as_ref()
            .is_some_and(|m| m.values().any(|v| *v != ProviderExecutionMode::DirectHttp))
        || p.call_flow.is_some_and(|f| {
            !matches!(f.call_adapter, CallAdapter::Auto | CallAdapter::Openai)
                || !matches!(
                    f.fingerprint_adapter,
                    FingerprintAdapter::Auto | FingerprintAdapter::Workbuddy
                )
                || !matches!(
                    f.special_adapter,
                    SpecialAdapter::Auto | SpecialAdapter::None
                )
        })
    {
        return Err(invalid());
    }
    if !p.api_key.is_empty() {
        session(expected, &p.api_key)?;
    }
    Ok(())
}
