//! Validated account-group membership, pool/account disables, and model-scoped constraints.

use super::*;
use std::borrow::Cow;

#[derive(Debug, Clone, Default)]
pub(super) struct CompiledModelRuleScope {
    disabled_provider_ids: HashSet<String>,
    disabled_credential_ids: HashSet<String>,
}

#[derive(Debug, Clone)]
pub(super) struct CompiledAccountGroupScope {
    active_accounts: HashSet<String>,
    account_providers: Arc<HashMap<String, String>>,
    disabled_models: HashSet<String>,
    model_rules: HashMap<String, CompiledModelRuleScope>,
}

impl CompiledAccountGroupScope {
    fn from_group(
        group: &AccountGroupYaml,
        account_providers: Arc<HashMap<String, String>>,
    ) -> Self {
        let disabled_providers: HashSet<&str> = group
            .disabled_provider_ids
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .collect();
        let disabled_credentials: HashSet<&str> = group
            .disabled_credential_ids
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .collect();

        let active_accounts = group
            .provider_credential_ids
            .iter()
            .map(|value| value.trim())
            .filter(|id| !id.is_empty())
            .filter(|id| !disabled_credentials.contains(*id))
            .filter(|id| {
                resolve_account_provider_id(id, &account_providers)
                    .is_none_or(|pid| !disabled_providers.contains(pid))
            })
            .map(str::to_owned)
            .collect::<HashSet<_>>();

        let disabled_models = group
            .disabled_models
            .iter()
            .map(|m| m.trim().to_owned())
            .filter(|m| !m.is_empty())
            .collect::<HashSet<_>>();

        let mut model_rules = HashMap::new();
        for (model_name, rule) in &group.model_rules {
            let trimmed_model = model_name.trim();
            if trimmed_model.is_empty() {
                continue;
            }
            let disabled_pids: HashSet<String> = rule
                .disabled_provider_ids
                .iter()
                .map(|id| id.trim().to_owned())
                .filter(|id| !id.is_empty())
                .collect();
            let disabled_cids: HashSet<String> = rule
                .disabled_credential_ids
                .iter()
                .map(|id| id.trim().to_owned())
                .filter(|id| !id.is_empty())
                .collect();
            if !disabled_pids.is_empty() || !disabled_cids.is_empty() {
                model_rules.insert(
                    trimmed_model.to_owned(),
                    CompiledModelRuleScope {
                        disabled_provider_ids: disabled_pids,
                        disabled_credential_ids: disabled_cids,
                    },
                );
            }
        }

        Self {
            active_accounts,
            account_providers,
            disabled_models,
            model_rules,
        }
    }

    fn has_model_restrictions_for(&self, model_keys: &[&str]) -> bool {
        model_keys
            .iter()
            .any(|key| self.disabled_models.contains(*key) || self.model_rules.contains_key(*key))
    }

    fn allows_account_for_models(&self, account_id: &str, model_keys: &[&str]) -> bool {
        if !self.active_accounts.contains(account_id) {
            return false;
        }
        if model_keys.is_empty() {
            return true;
        }
        if model_keys
            .iter()
            .any(|key| self.disabled_models.contains(*key))
        {
            return false;
        }
        let provider_id = resolve_account_provider_id(account_id, &self.account_providers);
        for key in model_keys {
            if let Some(rule) = self.model_rules.get(*key) {
                if rule.disabled_credential_ids.contains(account_id) {
                    return false;
                }
                if provider_id.is_some_and(|pid| rule.disabled_provider_ids.contains(pid)) {
                    return false;
                }
            }
        }
        true
    }
}

fn resolve_account_provider_id<'a>(
    account_id: &'a str,
    account_providers: &'a HashMap<String, String>,
) -> Option<&'a str> {
    account_providers
        .get(account_id)
        .map(String::as_str)
        .or_else(|| account_id.strip_suffix("::default"))
}

fn build_account_provider_lookup(compiled: &RouteConfigInner) -> Arc<HashMap<String, String>> {
    let mut lookup = HashMap::new();
    for provider in &compiled.providers {
        if provider.uses_provider_default_account() {
            lookup.insert(
                provider_default_account_id(&provider.id),
                provider.id.clone(),
            );
        } else {
            for credential in &provider.credential_pool {
                lookup.insert(credential.id.trim().to_owned(), provider.id.clone());
            }
        }
    }
    Arc::new(lookup)
}

fn model_keys_for<'a>(
    guard: &'a RouteConfigInner,
    model: Option<&'a str>,
    alias_slot: &'a mut Option<String>,
) -> Vec<&'a str> {
    let Some(raw) = model.map(str::trim).filter(|m| !m.is_empty()) else {
        return Vec::new();
    };
    *alias_slot = resolve_alias_inner(guard, raw);
    let mut keys = match alias_slot.as_deref() {
        Some(resolved) if resolved != raw => vec![raw, resolved],
        _ => vec![raw],
    };
    // A deny on a legacy spelling must also narrow requests for the pooled ID.
    if let Some(variants) = guard
        .model_pool
        .variants
        .get(alias_slot.as_deref().unwrap_or(raw))
    {
        keys.extend(variants.iter().map(String::as_str));
    }
    keys
}

pub(super) fn build_account_group_constraint(
    groups: &[AccountGroupYaml],
    compiled: &RouteConfigInner,
    account_group_id: Option<&str>,
) -> Result<RouteAccountGroupConstraint, RouteAccountGroupSelectionError> {
    let Some(requested_group_id) = account_group_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Ok(RouteAccountGroupConstraint {
            requested_group_id: None,
            allowed_account_ids: None,
            clauses: Vec::new(),
        });
    };

    let Some(group) = groups
        .iter()
        .find(|group| group.id.trim() == requested_group_id)
    else {
        return Err(RouteAccountGroupSelectionError::NotFound(
            requested_group_id.to_string(),
        ));
    };

    if !group.enabled.unwrap_or(true) {
        return Err(RouteAccountGroupSelectionError::Disabled(
            requested_group_id.to_string(),
        ));
    }

    let lookup = build_account_provider_lookup(compiled);
    let scope = CompiledAccountGroupScope::from_group(group, lookup);
    let allowed_account_ids = Some(scope.active_accounts.clone());
    Ok(RouteAccountGroupConstraint {
        requested_group_id: Some(requested_group_id.to_string()),
        allowed_account_ids,
        clauses: vec![vec![scope]],
    })
}

fn route_candidate_account_id(candidate: &RouteCandidate) -> String {
    candidate
        .provider_credential_id
        .as_deref()
        .or(candidate.payload.credential_id.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| provider_default_account_id(&candidate.provider_account_id))
}

#[cfg(test)]
pub(super) fn candidate_account_group_member_id(candidate: &RouteCandidate) -> String {
    route_candidate_account_id(candidate)
}

impl RouteAccountGroupConstraint {
    pub fn intersect(&mut self, other: &Self) {
        if let Some(allowed) = &other.allowed_account_ids {
            match &mut self.allowed_account_ids {
                Some(current) => current.retain(|id| allowed.contains(id)),
                None => self.allowed_account_ids = Some(allowed.clone()),
            }
        }
        if !other.clauses.is_empty() {
            self.clauses.extend(other.clauses.iter().cloned());
        }
    }

    pub fn requested_group_id(&self) -> Option<&str> {
        self.requested_group_id.as_deref()
    }

    pub(crate) fn is_model_disabled(&self, guard: &RouteConfigInner, model: Option<&str>) -> bool {
        if model.is_none() || self.clauses.is_empty() {
            return false;
        }
        let mut alias_slot = None;
        let keys = model_keys_for(guard, model, &mut alias_slot);
        if keys.is_empty() {
            return false;
        }
        self.clauses.iter().any(|clause| {
            !clause.is_empty()
                && clause
                    .iter()
                    .all(|scope| keys.iter().any(|key| scope.disabled_models.contains(*key)))
        })
    }

    pub(crate) fn allowed_accounts_for_model<'a>(
        &'a self,
        guard: &RouteConfigInner,
        model: Option<&str>,
    ) -> Option<Cow<'a, HashSet<String>>> {
        let base = self.allowed_account_ids.as_ref()?;
        if model.is_none() || self.clauses.is_empty() {
            return Some(Cow::Borrowed(base));
        }
        let mut alias_slot = None;
        let keys = model_keys_for(guard, model, &mut alias_slot);
        if keys.is_empty()
            || !self
                .clauses
                .iter()
                .flatten()
                .any(|scope| scope.has_model_restrictions_for(&keys))
        {
            return Some(Cow::Borrowed(base));
        }
        let filtered = base
            .iter()
            .filter(|account_id| {
                self.clauses.iter().all(|clause| {
                    clause
                        .iter()
                        .any(|scope| scope.allows_account_for_models(account_id, &keys))
                })
            })
            .cloned()
            .collect::<HashSet<_>>();
        Some(Cow::Owned(filtered))
    }

    pub(crate) fn scoped_to_model(
        &self,
        snapshot: &RouteConfigSnapshot,
        model: Option<&str>,
    ) -> Self {
        let Some(narrowed) = self.allowed_accounts_for_model(snapshot.compiled(), model) else {
            return self.clone();
        };
        Self {
            requested_group_id: self.requested_group_id.clone(),
            allowed_account_ids: Some(narrowed.into_owned()),
            clauses: Vec::new(),
        }
    }

    pub fn allows_candidate(&self, candidate: &RouteCandidate) -> bool {
        self.allows_account_id(&route_candidate_account_id(candidate))
    }

    pub(crate) fn allows_account_id(&self, account_id: &str) -> bool {
        self.allowed_account_ids
            .as_ref()
            .is_none_or(|allowed| allowed.contains(account_id))
    }

    pub fn filter_candidates(&self, candidates: Vec<RouteCandidate>) -> Vec<RouteCandidate> {
        candidates
            .into_iter()
            .filter(|candidate| self.allows_candidate(candidate))
            .collect()
    }
}

impl RouteConfigSnapshot {
    /// Resolve a single-pass pre-route model replacement for the active entitlement pool(s).
    ///
    /// Only pools with `enabled != Some(false)` and `pre_model_mapping_enabled == true`
    /// participate. Replacement runs at most once (never recursively).
    pub fn resolve_pre_mapped_model(
        &self,
        requested_group_id: Option<&str>,
        key_group_ids: Option<&[String]>,
        model: &str,
    ) -> Option<String> {
        let raw_model = model.trim();
        if raw_model.is_empty() {
            return None;
        }
        let lookup_in = |group: &AccountGroupYaml| -> Option<String> {
            if !group.enabled.unwrap_or(true) || !group.pre_model_mapping_enabled {
                return None;
            }
            let target = group
                .pre_model_mappings
                .get(raw_model)
                .or_else(|| {
                    group
                        .pre_model_mappings
                        .iter()
                        .find_map(|(k, v)| (k.trim() == raw_model).then_some(v))
                })?
                .trim();
            (!target.is_empty() && target != raw_model).then(|| target.to_owned())
        };

        let groups = self.effective_account_groups();
        if let Some(explicit_id) = requested_group_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
        {
            if key_group_ids.is_some_and(|ids| !ids.iter().any(|id| id.trim() == explicit_id)) {
                return None;
            }
            return groups
                .iter()
                .find(|g| g.id.trim() == explicit_id)
                .and_then(lookup_in);
        }
        if let Some(bound_ids) = key_group_ids {
            for bound_id in bound_ids {
                let id = bound_id.trim();
                if let Some(mapped) = groups
                    .iter()
                    .find(|g| g.id.trim() == id)
                    .and_then(lookup_in)
                {
                    return Some(mapped);
                }
            }
            return None;
        }
        groups
            .iter()
            .find(|g| g.id.trim() == "default")
            .and_then(lookup_in)
    }

    pub fn access_key_group_constraint(&self, group_ids: &[String]) -> RouteAccountGroupConstraint {
        let selected: HashSet<&str> = group_ids.iter().map(String::as_str).collect();
        let lookup = build_account_provider_lookup(self.compiled());
        let scopes: Vec<CompiledAccountGroupScope> = self
            .effective_account_groups()
            .iter()
            .filter(|group| group.enabled.unwrap_or(true) && selected.contains(group.id.as_str()))
            .map(|group| CompiledAccountGroupScope::from_group(group, Arc::clone(&lookup)))
            .collect();
        let allowed_account_ids = scopes
            .iter()
            .flat_map(|scope| scope.active_accounts.iter().cloned())
            .collect();
        RouteAccountGroupConstraint {
            requested_group_id: None,
            allowed_account_ids: Some(allowed_account_ids),
            clauses: vec![scopes],
        }
    }

    pub(crate) fn group_allows_credential_for_model(
        &self,
        group: &AccountGroupYaml,
        credential_id: &str,
        model: Option<&str>,
    ) -> bool {
        if !group.enabled.unwrap_or(true) {
            return false;
        }
        let lookup = build_account_provider_lookup(self.compiled());
        let scope = CompiledAccountGroupScope::from_group(group, lookup);
        let mut alias_slot = None;
        let keys = model_keys_for(self.compiled(), model, &mut alias_slot);
        scope.allows_account_for_models(credential_id.trim(), &keys)
    }
}
