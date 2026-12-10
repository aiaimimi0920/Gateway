//! Bind manually supplied ASB tokens to their product before credential merging.
use super::{ProviderConfigYaml, ProviderCredentialYaml};
use crate::{protocol::dots as product, routing::candidate::ProviderAccountPayload};

fn owns(provider: &ProviderConfigYaml, credential: Option<&ProviderCredentialYaml>) -> bool {
    provider.preset.as_deref() == Some("dots")
        || provider.adapter.as_deref() == Some(product::ADAPTER)
        || credential
            .and_then(|c| c.auth_mode.as_deref())
            .or(provider.auth_mode.as_deref())
            == Some(product::AUTH_MODE)
        || url::Url::parse(
            credential
                .and_then(|c| c.base_url.as_deref())
                .unwrap_or(&provider.base_url),
        )
        .ok()
        .is_some_and(|url| url.host_str() == Some("codex-cloud-backend.chatgpt.com"))
}

fn claimed(provider: &ProviderConfigYaml) -> bool {
    owns(provider, None) || provider.credentials.iter().any(|c| owns(provider, Some(c)))
}

pub(super) fn validate_declaration(cfg: &ProviderConfigYaml) -> anyhow::Result<()> {
    if !claimed(cfg) {
        return Ok(());
    }
    // Another application's rotating token is never refreshed by this channel.
    // Identity and expiry are account-owned, not inherited from a pool.
    if !cfg.explicit_credentials_only
        || !cfg.api_key.is_empty()
        || cfg.auth_token.is_some()
        || !cfg.headers.is_empty()
        || !cfg.extra_body.is_empty()
        || cfg.session_auth.is_some()
        || cfg.keepalive.is_some()
        || cfg.expires_at.is_some()
        || cfg.codex_basispoints_enabled
        || cfg.protocol_profile.as_deref().is_some_and(|p| p != "dots")
        || cfg
            .protocol_family
            .as_deref()
            .is_some_and(|f| f != crate::protocol::registry::OPENAI_CHAT_FAMILY)
        || cfg.credentials.iter().any(|c| {
            c.auth_token.is_some()
                || c.copilot_github_token.is_some()
                || c.grok_oauth.is_some()
                || c.luma_oauth.is_some()
                || c.kiro_oauth.is_some()
                || c.quick_oauth.is_some()
                || c.vertex_oauth.is_some()
                || c.dim_oauth.is_some()
                || c.nous_portal.is_some()
                || c.lobsterai.is_some()
                || c.freebuff_session.is_some()
                || c.accio_sgcookie.is_some()
                || c.refresh_token.is_some()
                || c.refresh_endpoint.is_some()
                || c.refresh_client_id.is_some()
                || c.token_expires_in_secs.is_some()
                || c.discovery.is_some()
                || c.discovery_job.is_some()
                || c.model_catalog.is_some()
                || c.dim_catalog.is_some()
                || c.lobsterai_catalog.is_some()
                || c.codex_basispoints_enabled == Some(true)
        })
    {
        return Err(product::invalid().into());
    }
    Ok(())
}

pub(super) fn validate_final(
    cfg: &ProviderConfigYaml,
    payload: &ProviderAccountPayload,
) -> anyhow::Result<()> {
    if claimed(cfg) {
        if !product::owns_payload(payload) {
            return Err(product::invalid().into());
        }
        product::validate(payload)?;
    }
    Ok(())
}

#[cfg(all(test, feature = "line-dots-cloud-session-api"))]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn definition() -> Value {
        json!({
            "id": "dots-test", "preset": "dots", "base_url": product::BASE_URL,
            "explicit_credentials_only": true, "credentials": []
        })
    }

    fn compile(value: Value) -> anyhow::Result<super::super::CompiledProvider> {
        super::super::provider_compilation::compile_provider(serde_json::from_value(value)?)
    }

    #[test]
    fn dots_empty_pool_has_no_account_or_invented_model() {
        let provider = compile(definition()).unwrap();
        assert!(provider.credential_pool.is_empty());
        assert_eq!(provider.payload.adapter, product::ADAPTER);
        assert_eq!(
            provider.payload.auth_mode.as_deref(),
            Some(product::AUTH_MODE)
        );
        assert!(provider.payload.default_model.is_none());
    }

    #[test]
    fn dots_explicit_account_keeps_fixed_audience_and_no_refresh() {
        let mut cfg = definition();
        cfg["credentials"] = json!([{
            "id":"a", "api_key":"synthetic-token",
            "headers":{"ChatGPT-Account-ID":"fixture-account"},
            "supported_models":["fixture-model"]
        }]);
        let provider = compile(cfg.clone()).unwrap();
        assert_eq!(provider.credential_pool.len(), 1);
        for field in [
            "refresh_token",
            "refresh_endpoint",
            "refresh_client_id",
            "auth_token",
            "copilot_github_token",
            "accio_sgcookie",
        ] {
            let mut invalid = cfg.clone();
            invalid["credentials"][0][field] = json!("synthetic");
            assert!(compile(invalid).is_err(), "{field}");
        }
        cfg["credentials"][0]["base_url"] = json!("https://example.invalid");
        assert!(compile(cfg).is_err());
    }

    #[test]
    fn dots_rejects_shared_identity_and_generic_probe_evidence() {
        for field in ["api_key", "auth_token"] {
            let mut cfg = definition();
            cfg[field] = json!("synthetic");
            assert!(compile(cfg).is_err(), "{field}");
        }
        let mut cfg = definition();
        cfg["protocol_profile"] = json!("chatgpt_codex_backend");
        assert!(compile(cfg).is_err());
        let mut cfg = definition();
        cfg["credentials"] = json!([{
            "id":"a", "api_key":"synthetic-token",
            "discovery_job":{"id":"fixture", "status":"pending"}
        }]);
        assert!(compile(cfg).is_err());
    }
}
