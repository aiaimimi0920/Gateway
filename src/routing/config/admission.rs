//! Read-only catalogue admission: no credential selection, secret cloning, randomness or RR mutation.
use super::*;
#[cfg(test)]
mod tests;

impl RouteConfigSnapshot {
    pub(crate) fn model_inventory_for_admission(&self) -> Vec<ModelInfo> {
        model_catalog::list_model_inventory_inner(self.compiled())
    }

    /// Authorization diagnostics deliberately ignore manual disable and transient health.
    /// An entitled but unavailable account is not an invalid caller credential.
    pub(crate) fn has_authorized_model(
        &self,
        requested: Option<&str>,
        constraint: &RouteAccountGroupConstraint,
    ) -> bool {
        let guard = self.compiled();
        let Some(first) = requested.map(str::trim).filter(|m| !m.is_empty()) else {
            return single_hop_authorized(guard, None, constraint);
        };
        let mut current = first;
        let mut visited = HashSet::<String>::new();
        for hop in 0..=model_fallback::MAX_MODEL_FALLBACK_HOPS {
            let alias = resolve_alias_inner(guard, current);
            let resolved = alias.as_deref().unwrap_or(current);
            if visited.contains(current) || visited.contains(resolved) {
                break;
            }
            visited.insert(current.to_owned());
            visited.insert(resolved.to_owned());
            if constraint.is_model_disabled(guard, Some(current))
                || model_fallback::is_model_disabled_by_route(guard, resolved)
            {
                return false;
            }
            if single_hop_authorized(guard, Some(current), constraint) {
                return true;
            }
            if hop == model_fallback::MAX_MODEL_FALLBACK_HOPS {
                break;
            }
            let Some(next) = model_fallback::next_fallback_model(guard, resolved) else {
                break;
            };
            current = next;
        }
        false
    }

    pub(crate) fn has_admitted_candidate(
        &self,
        requested: &str,
        constraint: Option<&RouteAccountGroupConstraint>,
        providers: Option<&[String]>,
        admit: &dyn Fn(&str, &str, &str) -> bool,
    ) -> bool {
        let guard = self.compiled();
        let mut current = requested.trim();
        let mut visited = HashSet::<String>::new();
        for hop in 0..=model_fallback::MAX_MODEL_FALLBACK_HOPS {
            let alias = resolve_alias_inner(guard, current);
            let model = alias.as_deref().unwrap_or(current);
            if visited.contains(current) || visited.contains(model) {
                return false;
            }
            visited.insert(current.to_owned());
            visited.insert(model.to_owned());
            if constraint.is_some_and(|c| c.is_model_disabled(guard, Some(current)))
                || model_fallback::is_model_disabled_by_route(guard, model)
            {
                return false;
            }
            let accounts_cow =
                constraint.and_then(|c| c.allowed_accounts_for_model(guard, Some(current)));
            let accounts = accounts_cow.as_deref();
            let available: HashSet<&str> = guard
                .providers
                .iter()
                .filter(|p| {
                    guard.model_pool.allows(model, &p.id)
                        && providers.is_none_or(|ids| ids.contains(&p.id))
                        && provider_available(p, model, accounts, Some(admit))
                })
                .map(|p| p.id.as_str())
                .collect();
            let single_ok = model_catalog::single_hop_has_available_candidate_for_admission(
                guard,
                current,
                model,
                &available,
                accounts.is_some(),
            );
            if single_ok {
                return true;
            }
            if hop == model_fallback::MAX_MODEL_FALLBACK_HOPS {
                break;
            }
            let Some(next) = model_fallback::next_fallback_model(guard, model) else {
                break;
            };
            current = next;
        }
        false
    }
}

fn single_hop_authorized(
    guard: &RouteConfigInner,
    requested: Option<&str>,
    constraint: &RouteAccountGroupConstraint,
) -> bool {
    let alias = requested.and_then(|model| resolve_alias_inner(guard, model));
    let model = alias.as_deref().or(requested);
    let allowed_cow = constraint.allowed_accounts_for_model(guard, requested);
    let allowed = allowed_cow.as_deref();
    guard.providers.iter().any(|p| {
        if model.is_some_and(|m| !guard.model_pool.allows(m, &p.id)) {
            return false;
        }
        if let Some(m) = model.filter(|m| p.pool_targets.contains_key(*m)) {
            return if p.uses_provider_default_account() {
                allowed.is_none_or(|ids| ids.contains(&provider_default_account_id(&p.id)))
                    && p.native_spelling(m, None).is_some()
            } else {
                p.credential_pool.iter().any(|c| {
                    allowed.is_none_or(|ids| ids.contains(&c.id))
                        && p.credential_pool_auth_policy.allows(c)
                        && p.native_spelling(m, Some(c)).is_some()
                })
            };
        }
        let translated = model.and_then(|m| p.model_map.get(m).map(String::as_str));
        if p.uses_provider_default_account() {
            return allowed.is_none_or(|ids| ids.contains(&provider_default_account_id(&p.id)))
                && crate::protocol::vercel_free::account_allows(&p.payload, translated.or(model))
                && model.is_none_or(|m| {
                    p.supported_models.is_empty() || model_mapping::provider_supports_model(p, m)
                });
        }
        p.credential_pool.iter().any(|c| {
            allowed.is_none_or(|ids| ids.contains(&c.id))
                && p.credential_pool_auth_policy.allows(c)
                && (candidates::credential_supports_model(c, model, translated)
                    || model
                        .and_then(|m| p.model_map_targets.get(m))
                        .is_some_and(|targets| {
                            targets.iter().any(|target| {
                                candidates::credential_supports_model(c, model, Some(target))
                            })
                        }))
        })
    })
}

pub(super) fn provider_available(
    p: &CompiledProvider,
    model: &str,
    accounts: Option<&HashSet<String>>,
    admit: candidates::Admission<'_>,
) -> bool {
    if p.pool_targets.contains_key(model) {
        return p.pool_available(model, accounts, admit);
    }
    if let Some(targets) = p.model_map_targets.get(model) {
        return targets.iter().any(|target| {
            model_mapping::eligible_credentials(p, model, target, accounts, admit).is_some()
        });
    }
    let upstream = p.model_map.get(model).map(String::as_str).unwrap_or(model);
    if p.uses_provider_default_account() {
        let id = provider_default_account_id(&p.id);
        return p.credential_pool_auth_policy.is_any()
            && crate::protocol::vercel_free::account_allows(&p.payload, Some(upstream))
            && accounts.is_none_or(|ids| ids.contains(&id))
            && (accounts.is_none()
                || p.supported_models.is_empty()
                || model_mapping::provider_supports_model(p, model))
            && candidates::admits(admit, &p.id, &id, Some(upstream));
    }
    let available = |c: &&CompiledCredential| {
        c.enabled
            && !c.discovery_required
            && accounts.is_none_or(|ids| ids.contains(&c.id))
            && crate::protocol::vercel_free::account_allows(&c.payload, Some(upstream))
    };
    let matched = |c: &&CompiledCredential| {
        candidates::credential_supports_model(c, Some(model), Some(upstream))
            && p.credential_pool_auth_policy.allows(c)
    };
    let has_static_match = p
        .credential_pool
        .iter()
        .filter(available)
        .any(|c| matched(&c));
    p.credential_pool.iter().filter(available).any(|c| {
        (if has_static_match {
            matched(&c)
        } else {
            accounts.is_none()
                && p.credential_pool_auth_policy.is_any()
                && c.discovery.is_none()
                && (!crate::protocol::vercel_free::owns_payload(&p.payload)
                    || !c.explicit_model_selection)
        }) && candidates::admits(admit, &p.id, &c.id, Some(upstream))
    })
}
