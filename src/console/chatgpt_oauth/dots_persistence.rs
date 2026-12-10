//! Project a fresh OAuth grant into the Dots pool, never the Codex model catalog.
use super::material::Material;
use crate::{error::GatewayError, routing::config::RouteConfigYaml, state::AppState};
use sha2::{Digest, Sha256};
use std::time::Instant;

fn rejected() -> GatewayError {
    GatewayError::bad_request(
        "Dots OAuth account could not be saved; refresh configuration and retry",
    )
    .with_code("dots_oauth_save_rejected")
}

fn prepare(
    document: &mut RouteConfigYaml,
    provider: &str,
    material: &Material,
) -> Result<String, GatewayError> {
    let target = document
        .providers
        .iter_mut()
        .find(|p| p.id == provider && p.preset.as_deref() == Some("dots"))
        .ok_or_else(rejected)?;
    if material.account.is_empty() {
        return Err(rejected());
    }
    let matches: Vec<_> = target
        .credentials
        .iter()
        .enumerate()
        .filter_map(|(index, credential)| {
            credential
                .headers
                .iter()
                .any(|(name, value)| {
                    name.eq_ignore_ascii_case("chatgpt-account-id") && value == &material.account
                })
                .then_some(index)
        })
        .collect();
    if matches.len() > 1 {
        return Err(rejected());
    }
    let index = if let Some(index) = matches.first() {
        *index
    } else {
        let id = format!(
            "dots-{}",
            hex::encode(Sha256::digest(material.account.as_bytes()))
        );
        if target
            .credentials
            .iter()
            .any(|c| c.id.as_deref() == Some(&id))
        {
            return Err(rejected());
        }
        target.credentials.push(
            serde_json::from_value(serde_json::json!({"id":id,"enabled":true}))
                .map_err(|_| rejected())?,
        );
        target.credentials.len() - 1
    };
    let credential = &mut target.credentials[index];
    let id = credential
        .id
        .clone()
        .filter(|id| !id.is_empty())
        .ok_or_else(rejected)?;
    credential.api_key = Some(material.token.clone());
    credential.account_name = Some(material.email.clone());
    credential.expires_at = Some(material.expires_at.clone());
    // Dots owns only the fresh access grant; expiry requires another explicit sign-in.
    credential.refresh_token = None;
    credential.refresh_endpoint = None;
    credential.refresh_client_id = None;
    credential.token_expires_in_secs = None;
    credential
        .headers
        .retain(|name, _| !name.eq_ignore_ascii_case("chatgpt-account-id"));
    credential
        .headers
        .insert("ChatGPT-Account-ID".into(), material.account.clone());
    Ok(id)
}

pub(super) async fn save(
    state: &AppState,
    provider: &str,
    material: &Material,
    deadline: Instant,
) -> Result<String, GatewayError> {
    if Instant::now() >= deadline {
        return Err(rejected());
    }
    let snapshot = state.route_config.snapshot();
    let mut document = snapshot.document().clone();
    let id = prepare(&mut document, provider, material)?;
    // Normal compilation enforces Dots audience, token and header boundaries before persistence.
    crate::console::document::validate_route_document(document.clone()).map_err(|_| rejected())?;
    if Instant::now() >= deadline {
        return Err(rejected());
    }
    state
        .route_config_runtime
        .as_ref()
        .ok_or_else(rejected)?
        .commit_document(
            snapshot.revision().id(),
            document,
            Some("Import Dots OAuth credential".into()),
        )
        .await
        .map_err(|error| rejected().with_code(error.code()))?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn material() -> Material {
        Material {
            token: "new-access".into(),
            refresh: "must-not-save".into(),
            account: "account".into(),
            email: "fixture@example.invalid".into(),
            expires: 3600,
            expires_at: "2030-01-01T00:00:00Z".into(),
        }
    }
    fn document() -> RouteConfigYaml {
        serde_json::from_value(serde_json::json!({"providers":[
            {"id":"dots","preset":"dots","base_url":"https://codex-cloud-backend.chatgpt.com","explicit_credentials_only":true},
            {"id":"other","base_url":"https://example.invalid","api_key":"untouched"}
        ]})).unwrap()
    }
    #[test]
    fn dots_oauth_projects_only_access_identity_and_expiry() {
        let mut doc = document();
        let other = serde_json::to_value(&doc.providers[1]).unwrap();
        let id = prepare(&mut doc, "dots", &material()).unwrap();
        assert!(id.starts_with("dots-"));
        assert_eq!(prepare(&mut doc, "dots", &material()).unwrap(), id);
        assert_eq!(doc.providers[0].credentials.len(), 1);
        let c = &doc.providers[0].credentials[0];
        assert_eq!(c.api_key.as_deref(), Some("new-access"));
        assert!(
            c.refresh_token.is_none()
                && c.refresh_endpoint.is_none()
                && c.refresh_client_id.is_none()
        );
        assert!(c.token_expires_in_secs.is_none() && c.supported_models.is_empty());
        assert_eq!(c.expires_at.as_deref(), Some("2030-01-01T00:00:00Z"));
        assert_eq!(serde_json::to_value(&doc.providers[1]).unwrap(), other);
        assert!(!serde_json::to_string(&doc)
            .unwrap()
            .contains("must-not-save"));
    }
    #[test]
    fn dots_oauth_rejects_channel_changes_and_preserves_existing_models() {
        let mut doc = document();
        prepare(&mut doc, "dots", &material()).unwrap();
        let c = &mut doc.providers[0].credentials[0];
        c.supported_models = vec!["manual-model".into()];
        c.headers.clear();
        c.headers
            .insert("chatgpt-account-id".into(), "account".into());
        prepare(&mut doc, "dots", &material()).unwrap();
        assert_eq!(
            doc.providers[0].credentials[0].supported_models,
            ["manual-model"]
        );
        assert_eq!(doc.providers[0].credentials[0].headers.len(), 1);
        doc.providers[0].preset = Some("chatgpt-codex-oauth-official-api".into());
        assert!(prepare(&mut doc, "dots", &material()).is_err());
    }

    #[test]
    fn dots_oauth_rejects_ambiguous_identity_without_mutation() {
        let mut doc = document();
        prepare(&mut doc, "dots", &material()).unwrap();
        let mut duplicate = doc.providers[0].credentials[0].clone();
        duplicate.id = Some("another-id".into());
        doc.providers[0].credentials.push(duplicate);
        let before = serde_json::to_value(&doc).unwrap();
        assert!(prepare(&mut doc, "dots", &material()).is_err());
        assert_eq!(serde_json::to_value(&doc).unwrap(), before);
        doc.providers[0].credentials.pop();
        doc.providers[0].credentials[0].headers.clear();
        let before = serde_json::to_value(&doc).unwrap();
        assert!(prepare(&mut doc, "dots", &material()).is_err());
        assert_eq!(serde_json::to_value(&doc).unwrap(), before);
    }

    #[cfg(feature = "line-dots-cloud-session-api")]
    #[test]
    fn dots_oauth_projection_passes_real_compilation_and_rejects_invalid_material() {
        for (token, account, valid) in [
            ("valid-access".to_string(), "account".to_string(), true),
            ("invalid token".into(), "account".into(), false),
            ("valid-access".into(), "invalid account".into(), false),
            ("x".repeat(32 * 1024 + 1), "account".into(), false),
            ("valid-access".into(), "x".repeat(257), false),
        ] {
            let mut doc = document();
            let mut grant = material();
            grant.token = token;
            grant.account = account;
            prepare(&mut doc, "dots", &grant).unwrap();
            assert_eq!(
                crate::console::document::validate_route_document(doc).is_ok(),
                valid
            );
        }
    }
}
