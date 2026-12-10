//! Lock token-bearing requests to the ASB origin before any generic transport can run.
use super::{invalid, ADAPTER, AUTH_MODE, BASE_URL};
use crate::{
    error::GatewayError,
    protocol::{
        call_flow::{CallAdapter, FingerprintAdapter, SpecialAdapter},
        request_profile::RequestClientProfile,
    },
    routing::candidate::{ProviderAccountPayload, ProviderExecutionMode},
};

pub fn owns_payload(payload: &ProviderAccountPayload) -> bool {
    payload.adapter == ADAPTER
        || payload.auth_mode.as_deref() == Some(AUTH_MODE)
        || url::Url::parse(&payload.base_url)
            .ok()
            .is_some_and(|url| url.host_str() == Some("codex-cloud-backend.chatgpt.com"))
}

pub fn validate(payload: &ProviderAccountPayload) -> Result<(), GatewayError> {
    if !owns_payload(payload) {
        return Ok(());
    }
    if payload.adapter != ADAPTER
        || ![BASE_URL, "https://codex-cloud-backend.chatgpt.com/"]
            .contains(&payload.base_url.as_str())
        || payload.auth_mode.as_deref() != Some(AUTH_MODE)
        || !matches!(
            payload.request_client_profile,
            None | Some(RequestClientProfile::Auto)
        )
        || payload.auth_header_name.is_some()
        || payload.auth_token.is_some()
        || payload.keepalive.is_some()
        || payload.session_auth.is_some()
        || payload.runtime_state_object_key.is_some()
        || !payload.discovered_protocols.is_empty()
        || payload
            .extra_body
            .as_ref()
            .is_some_and(|body| !body.is_empty())
        || payload
            .execution_mode
            .is_some_and(|mode| mode != ProviderExecutionMode::DirectHttp)
        || payload
            .endpoint_execution_modes
            .as_ref()
            .is_some_and(|modes| !modes.is_empty())
        || [
            &payload.responses_path,
            &payload.chat_completions_path,
            &payload.messages_path,
            &payload.completions_path,
            &payload.embeddings_path,
            &payload.audio_speech_path,
            &payload.audio_transcriptions_path,
            &payload.search_path,
            &payload.fetch_path,
            &payload.research_path,
            &payload.balance_path,
        ]
        .iter()
        .any(|path| path.is_some())
        || payload.call_flow.is_some_and(|flow| {
            flow.call_adapter != CallAdapter::Auto
                || !matches!(
                    flow.special_adapter,
                    SpecialAdapter::Auto | SpecialAdapter::Dots
                )
                || !matches!(
                    flow.fingerprint_adapter,
                    FingerprintAdapter::Auto | FingerprintAdapter::Session
                )
        })
    {
        return Err(invalid());
    }
    // Empty pools and explicitly cleared secrets remain editable configuration.
    // The executor rejects an empty token before any network request.
    if payload.api_key.len() > 32 * 1024
        || payload.api_key.bytes().any(|b| b <= 0x20 || b >= 0x7f)
        || payload.api_key.starts_with(['{', '['])
        || payload.headers.len() > 1
        || payload.headers.iter().any(|(name, value)| {
            !name.eq_ignore_ascii_case("chatgpt-account-id")
                || value.is_empty()
                || value.len() > 256
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
    {
        return Err(invalid());
    }
    Ok(())
}
