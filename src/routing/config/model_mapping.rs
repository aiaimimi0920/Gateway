//! Multi-target mappings select a model once per candidate, before upstream I/O.
use super::*;
use rand::seq::SliceRandom;

pub(super) fn deserialize_targets<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<HashMap<String, Vec<String>>, D::Error> {
    let mappings = HashMap::<String, Vec<String>>::deserialize(deserializer)?;
    let valid_name = crate::provider_model_id::valid_structure;
    if mappings.len() > 512
        || mappings.iter().any(|(source, targets)| {
            !valid_name(source)
                || targets.is_empty()
                || targets.len() > 32
                || targets.iter().any(|target| !valid_name(target))
                || targets.iter().collect::<HashSet<_>>().len() != targets.len()
        })
    {
        return Err(serde::de::Error::custom("Invalid model_map_targets: exact names (1..2048 bytes, product-checked at compilation), 1..32 unique targets, at most 512 mappings."));
    }
    Ok(mappings)
}

pub(super) fn provider_supports_model(provider: &CompiledProvider, model: &str) -> bool {
    let targets = provider.model_map_targets.get(model);
    provider.pool_targets.contains_key(model)
        || provider.supports_exact_model(model)
        || provider
            .model_map
            .get(model)
            .is_some_and(|mapped| provider.supports_exact_model(mapped))
        || targets.is_some_and(|targets| {
            targets
                .iter()
                .any(|target| provider.supports_exact_model(target))
        })
        || provider.credential_pool.iter().any(|credential| {
            // A concrete account catalogue is model support, even if the provider summary is stale.
            !credential.supported_models.is_empty()
                && candidates::credential_supports_model(
                    credential,
                    Some(model),
                    provider.model_map.get(model).map(String::as_str),
                )
        })
        || targets.is_some_and(|targets| {
            targets
                .iter()
                .any(|target| target_is_available(provider, model, target, None))
        })
}

pub(super) fn eligible_credentials(
    provider: &CompiledProvider,
    original: &str,
    target: &str,
    allowed: Option<&HashSet<String>>,
    admission: candidates::Admission<'_>,
) -> Option<Vec<usize>> {
    if provider.uses_provider_default_account() {
        if !provider.credential_pool_auth_policy.is_any() {
            return None;
        }
        return (crate::protocol::vercel_free::account_allows(&provider.payload, Some(target))
            && candidates::admits(
                admission,
                &provider.id,
                &provider_default_account_id(&provider.id),
                Some(target),
            )
            && allowed.is_none_or(|ids| ids.contains(&provider_default_account_id(&provider.id)))
            && (provider.supported_models.is_empty()
                || provider.supports_exact_model(original)
                || provider.supports_exact_model(target)))
        .then(Vec::new);
    }
    let eligible: Vec<_> = provider
        .credential_pool
        .iter()
        .enumerate()
        .filter(|(_, credential)| {
            credential_eligible(credential, original, target, allowed)
                && provider.credential_pool_auth_policy.allows(credential)
                && candidates::admits(admission, &provider.id, &credential.id, Some(target))
        })
        .map(|(index, _)| index)
        .collect();
    (!eligible.is_empty()).then_some(eligible)
}

fn credential_eligible(
    credential: &CompiledCredential,
    original: &str,
    target: &str,
    allowed: Option<&HashSet<String>>,
) -> bool {
    credential.enabled
        && !credential.discovery_required
        && allowed.is_none_or(|ids| ids.contains(&credential.id))
        && candidates::credential_supports_model(credential, Some(original), Some(target))
}

fn target_is_available(
    provider: &CompiledProvider,
    original: &str,
    target: &str,
    allowed: Option<&HashSet<String>>,
) -> bool {
    if provider.uses_provider_default_account() {
        return eligible_credentials(provider, original, target, allowed, None).is_some();
    }
    provider.credential_pool.iter().any(|credential| {
        credential_eligible(credential, original, target, allowed)
            && provider.credential_pool_auth_policy.allows(credential)
    })
}

pub(super) fn mapping_available(provider: &CompiledProvider, model: &str) -> bool {
    provider.model_map_targets.get(model).map_or_else(
        || {
            provider.credential_pool_auth_policy.is_any()
                || candidates::has_model_eligible_oauth_credential(provider, model)
        },
        |targets| {
            targets
                .iter()
                .any(|target| target_is_available(provider, model, target, None))
        },
    )
}

#[cfg(test)]
pub(super) fn select_mapped_payload(
    provider: &CompiledProvider,
    original: &str,
    allowed: Option<&HashSet<String>>,
) -> Option<(String, ProviderAccountPayload)> {
    select_mapped_payload_filtered(provider, original, allowed, None, true)
}

pub(super) fn select_mapped_payload_filtered(
    provider: &CompiledProvider,
    original: &str,
    allowed: Option<&HashSet<String>>,
    admission: candidates::Admission<'_>,
    rotate: bool,
) -> Option<(String, ProviderAccountPayload)> {
    let viable: Vec<_> = provider
        .model_map_targets
        .get(original)?
        .iter()
        .filter(|target| {
            eligible_credentials(provider, original, target, allowed, admission).is_some()
        })
        .collect();
    let model = viable.choose(&mut rand::thread_rng())?;
    // Recheck admission for the chosen target; runtime restrictions may change after viability checks.
    let credentials = eligible_credentials(provider, original, model, allowed, admission)?;
    let payload = if credentials.is_empty() {
        provider.payload.clone()
    } else {
        let counter = if rotate {
            provider.credential_counter.fetch_add(1, Ordering::Relaxed)
        } else {
            provider.credential_counter.load(Ordering::Relaxed)
        };
        candidates::apply_token_override(
            &provider.credential_pool[credentials[counter % credentials.len()]],
        )
    };
    Some(((*model).clone(), payload))
}

/// Console tests retain the exact selected credential; mapping never switches accounts.
pub(crate) fn model_for_probe(
    provider: &CompiledProvider,
    credential_id: &str,
    model: &str,
) -> Option<String> {
    if provider.pool_targets.contains_key(model) {
        let cred = provider
            .credential_pool
            .iter()
            .find(|c| c.id == credential_id);
        return provider.native_spelling(model, cred).map(str::to_owned);
    }
    if provider.model_map_targets.contains_key(model) {
        let allowed = HashSet::from([credential_id.to_string()]);
        let targets: Vec<_> = provider
            .model_map_targets
            .get(model)?
            .iter()
            // This is an explicit management probe, not a business pool selection.
            .filter(|target| {
                provider.credential_pool.iter().any(|credential| {
                    credential_eligible(credential, model, target, Some(&allowed))
                }) || (provider.uses_provider_default_account()
                    && allowed.contains(&provider_default_account_id(&provider.id))
                    && (provider.supported_models.is_empty()
                        || provider.supports_exact_model(model)
                        || provider.supports_exact_model(target)))
            })
            .collect();
        targets
            .choose(&mut rand::thread_rng())
            .map(|model| (*model).clone())
    } else {
        Some(
            provider
                .model_map
                .get(model)
                .cloned()
                .unwrap_or_else(|| model.to_string()),
        )
    }
}
