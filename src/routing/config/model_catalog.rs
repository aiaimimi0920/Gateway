//! Public model discovery filtered by available runtime accounts, including
//! cycle-bounded `ModelRoute.fallback_model` availability chains.

use super::*;

pub(super) fn list_models_inner(guard: &RouteConfigInner) -> Vec<ModelInfo> {
    let available = guard
        .providers
        .iter()
        .filter(|p| provider_has_available_account(p))
        .map(|p| p.id.as_str())
        .collect();
    list_model_inventory_inner(guard)
        .into_iter()
        .filter(|m| model_has_available_candidate(guard, &m.id, &available))
        .collect()
}

// Internal inventory only. Callers MUST apply authorization and runtime admission before exposure.
pub(super) fn list_model_inventory_inner(guard: &RouteConfigInner) -> Vec<ModelInfo> {
    let mut model_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    // Provider supported_models lists.
    for p in &guard.providers {
        model_ids.extend(p.model_map.keys().cloned());
        model_ids.extend(p.model_map_targets.keys().cloned());
        // A credential can name private wire targets outside the published catalogue.
        // Explicit selections and fetched catalogues already feed the provider summary.
        for m in &p.supported_models {
            model_ids.insert(guard.model_pool.public(m).to_owned());
        }
        if p.supported_models.is_empty()
            && p.model_map.is_empty()
            && p.model_map_targets.is_empty()
            && p.credential_pool_auth_policy.is_any()
        {
            for m in p.credential_pool.iter().flat_map(|c| &c.supported_models) {
                model_ids.insert(guard.model_pool.public(m).to_owned());
            }
        }
    }

    // Exact-match route patterns (no wildcard).
    for r in &guard.model_routes {
        if !r.pattern.contains('*') {
            model_ids.insert(r.pattern.clone());
        }
    }

    // Alias keys are the platform-facing names users should request
    // directly. Do not also expose alias targets here because they may be
    // provider-native model identifiers.
    for alias in guard.aliases.keys() {
        model_ids.insert(alias.clone());
    }

    let created = created_timestamp();

    model_ids
        .into_iter()
        .filter(|id| !super::search_tools::is_retired(id))
        .map(|id| ModelInfo {
            object: "model".to_string(),
            owned_by: "neuro-gateway".to_string(),
            created,
            id,
        })
        .collect()
}

fn provider_has_available_account(provider: &CompiledProvider) -> bool {
    (provider.uses_provider_default_account() && provider.credential_pool_auth_policy.is_any())
        || provider.credential_pool.iter().any(|credential| {
            credential.enabled && provider.credential_pool_auth_policy.allows(credential)
        })
}

pub(super) fn model_has_available_candidate(
    guard: &RouteConfigInner,
    requested_model: &str,
    available_provider_ids: &HashSet<&str>,
) -> bool {
    let mut current = requested_model;
    let mut visited = HashSet::<String>::new();

    for hop in 0..=model_fallback::MAX_MODEL_FALLBACK_HOPS {
        let resolved_alias = resolve_alias_inner(guard, current);
        let resolved_model = resolved_alias.as_deref().unwrap_or(current);
        if visited.contains(current) || visited.contains(resolved_model) {
            return false;
        }
        visited.insert(current.to_owned());
        visited.insert(resolved_model.to_owned());

        if super::search_tools::is_retired(resolved_model)
            || model_fallback::is_model_disabled_by_route(guard, resolved_model)
        {
            return false;
        }
        if single_hop_has_available_candidate(guard, resolved_model, available_provider_ids) {
            return true;
        }
        if hop == model_fallback::MAX_MODEL_FALLBACK_HOPS {
            break;
        }
        let Some(next) = model_fallback::next_fallback_model(guard, resolved_model) else {
            return false;
        };
        current = next;
    }
    false
}

fn single_hop_has_available_candidate(
    guard: &RouteConfigInner,
    resolved_model: &str,
    available_provider_ids: &HashSet<&str>,
) -> bool {
    let available = |id: &str| {
        guard.model_pool.allows(resolved_model, id)
            && available_provider_ids.contains(id)
            && guard.provider(id).is_some_and(|provider| {
                if provider.pool_targets.contains_key(resolved_model) {
                    return provider.pool_available(resolved_model, None, None);
                }
                if crate::protocol::vercel_free::owns_payload(&provider.payload) {
                    return admission::provider_available(provider, resolved_model, None, None);
                }
                super::search_tools::allows_model(provider, Some(resolved_model))
                    && model_mapping::mapping_available(provider, resolved_model)
                    && (provider.model_map_targets.contains_key(resolved_model)
                        || !provider
                            .credential_pool
                            .iter()
                            .any(|c| c.explicit_model_selection)
                        || provider.credential_pool.iter().any(|c| {
                            c.enabled
                                && !c.discovery_required
                                && provider.credential_pool_auth_policy.allows(c)
                                && candidates::credential_supports_model(
                                    c,
                                    Some(resolved_model),
                                    provider.model_map.get(resolved_model).map(String::as_str),
                                )
                        }))
            })
    };

    let mut matched_route = false;
    for route in guard
        .model_routes
        .iter()
        .filter(|route| glob_match(&route.pattern, resolved_model))
    {
        matched_route = true;
        if !route.enabled {
            continue;
        }
        if route
            .provider_ids
            .iter()
            .any(|provider_id| available(provider_id))
        {
            return true;
        }
    }
    if matched_route {
        return false;
    }

    let mut explicitly_supported = false;
    for provider in &guard.providers {
        let supports_model = model_mapping::provider_supports_model(provider, resolved_model);
        if supports_model {
            explicitly_supported = true;
            if available(&provider.id) {
                return true;
            }
        }
    }

    !explicitly_supported && available_provider_ids.iter().any(|id| available(id))
}

pub(super) fn single_hop_has_available_candidate_for_admission(
    guard: &RouteConfigInner,
    _raw_model: &str,
    resolved_model: &str,
    available_provider_ids: &HashSet<&str>,
    has_account_group_scope: bool,
) -> bool {
    single_hop_has_available_candidate(guard, resolved_model, available_provider_ids)
        || (has_account_group_scope
            && !guard.model_pool.managed(resolved_model)
            && guard.model_routes.iter().any(|r| {
                r.enabled && glob_match(&r.pattern, resolved_model) && !r.provider_ids.is_empty()
            })
            && guard.providers.iter().any(|p| {
                available_provider_ids.contains(p.id.as_str())
                    && model_mapping::provider_supports_model(p, resolved_model)
            }))
}

/// A fixed "created" timestamp (2026-01-01T00:00:00Z as UNIX seconds).
/// We use a constant rather than the current time so the response is stable.
fn created_timestamp() -> i64 {
    1_767_225_600 // 2026-01-01T00:00:00Z
}
