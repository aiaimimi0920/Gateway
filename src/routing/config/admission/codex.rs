//! Read only exact first-hop declarations. Never resolve a candidate (which could
//! rotate credentials), inspect fallback accounts or promote a catalog ID.
use super::*;
use crate::protocol::chatgpt::codex_client::catalog::capabilities::Capabilities;

impl RouteConfigSnapshot {
    // Store only positions in this immutable snapshot. A successful configuration
    // swap gets a new index; a failed or cancelled dry run cannot touch this one.
    fn codex_index(&self) -> HashMap<String, Vec<(usize, usize)>> {
        let mut index = HashMap::<String, Vec<_>>::new();
        for (pi, provider) in self.document().providers.iter().enumerate() {
            let Some(p) = self
                .compiled()
                .providers
                .get(pi)
                .filter(|p| p.id == provider.id)
            else {
                continue;
            };
            for (ci, credential) in provider.credentials.iter().enumerate() {
                let Some(catalog) = &credential.codex_catalog else {
                    continue;
                };
                let Some(c) = p
                    .credential_pool
                    .get(ci)
                    .filter(|c| credential.id.as_ref() == Some(&c.id))
                else {
                    continue;
                };
                if catalog.matches(provider.preset.as_deref(), &c.payload) {
                    for slug in catalog.models.keys() {
                        index.entry(slug.clone()).or_default().push((pi, ci));
                    }
                }
            }
        }
        index
    }

    pub(crate) fn codex_declarations(
        &self,
        model: &str,
        constraint: Option<&RouteAccountGroupConstraint>,
        providers: Option<&[String]>,
        admit: &dyn Fn(&str, &str, &str) -> bool,
    ) -> Vec<&Capabilities> {
        let Some(entries) = self
            .codex_capabilities
            .get_or_init(|| self.codex_index())
            .get(model)
        else {
            return Vec::new();
        };
        let guard = self.compiled();
        let allowed = constraint.and_then(|g| g.allowed_accounts_for_model(guard, Some(model)));
        let accounts = allowed.as_deref();
        let available = guard
            .providers
            .iter()
            .filter(|p| {
                guard.model_pool.allows(model, &p.id)
                    && providers.is_none_or(|ids| ids.contains(&p.id))
                    && provider_available(p, model, accounts, Some(admit))
            })
            .map(|p| p.id.as_str())
            .collect();
        let active = active_providers_at_hop(guard, model, &available, accounts.is_some());
        entries
            .iter()
            .filter_map(|&(pi, ci)| {
                let p = &guard.providers[pi];
                let c = &p.credential_pool[ci];
                if !active.iter().any(|a| std::ptr::eq(*a, p))
                    || !c.enabled
                    || c.discovery_required
                    || !p.credential_pool_auth_policy.allows(c)
                    || c.refresh_config
                        .as_ref()
                        .is_some_and(|r| !r.is_routing_active())
                    || accounts.is_some_and(|ids| !ids.contains(&c.id))
                    || !candidates::credential_supports_model(c, Some(model), Some(model))
                    || p.model_map.contains_key(model)
                    || p.model_map_targets.contains_key(model)
                    || (p.has_pool_target(model)
                        && p.native_spelling(model, Some(c)) != Some(model))
                    || !admit(&p.id, &c.id, model)
                {
                    return None;
                }
                self.document().providers[pi].credentials[ci]
                    .codex_catalog
                    .as_ref()?
                    .models
                    .get(model)
            })
            .collect()
    }
}
