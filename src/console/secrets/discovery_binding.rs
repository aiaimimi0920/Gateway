//! Keep stored discovery fingerprints behind the same boundary as their credentials.
use super::{RouteConfigYaml, SecretPatchError};
use std::collections::HashMap;

pub(super) fn contains_supplied(document: &RouteConfigYaml) -> bool {
    document
        .providers
        .iter()
        .flat_map(|provider| &provider.credentials)
        .filter_map(|credential| credential.discovery.as_ref())
        .any(|discovery| !discovery.binding.is_empty())
}

pub(super) fn restore(
    active: &RouteConfigYaml,
    draft: &mut RouteConfigYaml,
) -> Result<(), SecretPatchError> {
    if !draft
        .providers
        .iter()
        .flat_map(|provider| &provider.credentials)
        .filter_map(|credential| credential.discovery.as_ref())
        .any(|discovery| discovery.binding.is_empty())
    {
        return Ok(());
    }

    let saved: HashMap<_, _> = active
        .providers
        .iter()
        .flat_map(|provider| {
            let provider_id = provider.id.as_str();
            provider.credentials.iter().filter_map(move |credential| {
                Some((
                    (provider_id, credential.id.as_deref()?),
                    credential.discovery.as_ref()?,
                ))
            })
        })
        .collect();

    for (provider_index, provider) in draft.providers.iter_mut().enumerate() {
        for (index, credential) in provider.credentials.iter_mut().enumerate() {
            let Some(discovery) = credential
                .discovery
                .as_mut()
                .filter(|discovery| discovery.binding.is_empty())
            else {
                continue;
            };
            if let Some(original) = credential
                .id
                .as_deref()
                .and_then(|id| saved.get(&(provider.id.as_str(), id)).copied())
            {
                discovery.binding.clone_from(&original.binding);
                // A redacted receipt can preserve the original proof, not authorize a new one.
                if &*discovery == original {
                    continue;
                }
            }
            return Err(SecretPatchError::new(
                "discovery_binding_missing",
                Some(format!(
                    "/providers/{provider_index}/credentials/{index}/discovery"
                )),
                "Refresh account discovery before submitting changed evidence",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::secrets::{
        redact_route_document, resolve_secret_patches, route_config_request_requires_secret_grant,
        SecretPatch,
    };
    use serde_json::json;

    #[test]
    fn redacted_discovery_restores_only_the_same_account_and_evidence() {
        let url = "https://discovery.test";
        let key = "synthetic-discovery-secret";
        let binding = crate::provider_discovery::binding(url, key).unwrap();
        let active: RouteConfigYaml = serde_json::from_value(json!({
            "providers": [{"id":"fixture", "base_url":url, "adapter":"openai_compatible",
                "credentials":[{"id":"account-a", "api_key":key, "discovery":{
                    "source_url":url,"api_base":format!("{url}/v1"),"protocol":"chat_completions",
                    "models":["fixture-model"],"verified_models":["fixture-model"],
                    "checked_at":"2026-12-04T00:00:00Z","binding":binding}}]}],"model_routes":[]
        }))
        .unwrap();
        let draft = redact_route_document(&active).unwrap().document;
        let keeps = [SecretPatch::keep("/providers/0/credentials/0/api_key")];
        assert!(!serde_json::to_string(&draft).unwrap().contains(&binding));
        assert!(!route_config_request_requires_secret_grant(&draft, &keeps));
        assert!(route_config_request_requires_secret_grant(&active, &keeps));
        let restored = resolve_secret_patches(&active, draft.clone(), &keeps).unwrap();
        assert_eq!(
            restored.providers[0].credentials[0].discovery,
            active.providers[0].credentials[0].discovery
        );

        let mut tampered = draft.clone();
        tampered.providers[0].credentials[0]
            .discovery
            .as_mut()
            .unwrap()
            .verified_models
            .push("another-model".into());
        assert_eq!(
            resolve_secret_patches(&active, tampered, &keeps)
                .unwrap_err()
                .code(),
            "discovery_binding_missing"
        );
        let mut moved = draft;
        moved.providers[0].credentials[0].id = Some("account-b".into());
        assert_eq!(
            restore(&active, &mut moved).unwrap_err().code(),
            "discovery_binding_missing"
        );
    }
}
