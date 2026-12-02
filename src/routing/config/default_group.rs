//! Derived fallback and whole-provider pool membership never rewrite historical revision bytes.
use super::{
    effective_credential_id, provider_default_account_id, AccountGroupYaml, ProviderConfigYaml,
    RouteConfigYaml,
};
use std::collections::{HashMap, HashSet};

fn provider_account_ids(provider: &ProviderConfigYaml) -> Vec<String> {
    if provider.uses_provider_default_account() {
        vec![provider_default_account_id(provider.id.trim())]
    } else {
        provider
            .credentials
            .iter()
            .enumerate()
            .map(|(index, credential)| {
                effective_credential_id(&provider.id, index, credential)
                    .trim()
                    .to_owned()
            })
            .filter(|id| !id.is_empty())
            .collect()
    }
}

fn expand_group_members(
    group: &AccountGroupYaml,
    accounts_by_provider: &HashMap<&str, Vec<String>>,
    include_explicit_credentials: bool,
) -> Vec<String> {
    let excluded: HashSet<&str> = group
        .excluded_credential_ids
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .collect();
    let mut seen = HashSet::new();
    let mut expanded = Vec::new();
    if include_explicit_credentials {
        for raw_id in &group.provider_credential_ids {
            let trimmed = raw_id.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_owned()) {
                expanded.push(trimmed.to_owned());
            }
        }
    }
    for provider_id in &group.provider_ids {
        let trimmed_pid = provider_id.trim();
        if let Some(provider_accounts) = accounts_by_provider.get(trimmed_pid) {
            for account_id in provider_accounts {
                if !excluded.contains(account_id.as_str()) && seen.insert(account_id.clone()) {
                    expanded.push(account_id.clone());
                }
            }
        }
    }
    expanded
}

pub(super) fn effective_groups(document: &RouteConfigYaml) -> Vec<AccountGroupYaml> {
    let mut groups = document.account_groups.clone();
    let mut accounts_by_provider: HashMap<&str, Vec<String>> = HashMap::new();
    let mut ordered_accounts: Vec<String> = Vec::new();
    for provider in &document.providers {
        let pid = provider.id.trim();
        if pid.is_empty() {
            continue;
        }
        let ids = provider_account_ids(provider);
        ordered_accounts.extend(ids.iter().cloned());
        accounts_by_provider.entry(pid).or_default().extend(ids);
    }

    // Disabled groups and in-group disabled bindings still represent an explicit assignment:
    // do not bypass them by silently moving their members into an enabled fallback group.
    let mut assigned = HashSet::new();
    for group in &mut groups {
        if group.id.trim() == "default" {
            continue;
        }
        let expanded = expand_group_members(group, &accounts_by_provider, true);
        for id in &expanded {
            assigned.insert(id.clone());
        }
        group.provider_credential_ids = expanded;
    }

    if let Some(default_group) = groups.iter_mut().find(|g| g.id.trim() == "default") {
        let excluded: HashSet<String> = default_group
            .excluded_credential_ids
            .iter()
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty())
            .collect();
        let mut members = Vec::new();
        let mut seen = HashSet::new();
        for id in &ordered_accounts {
            if !assigned.contains(id) && !excluded.contains(id) && seen.insert(id.clone()) {
                members.push(id.clone());
            }
        }
        for id in expand_group_members(default_group, &accounts_by_provider, false) {
            if seen.insert(id.clone()) {
                members.push(id);
            }
        }
        default_group.id = "default".into();
        default_group.provider_credential_ids = members;
    } else {
        let mut members = Vec::new();
        let mut seen = HashSet::new();
        for id in ordered_accounts {
            if !assigned.contains(&id) && seen.insert(id.clone()) {
                members.push(id);
            }
        }
        groups.push(AccountGroupYaml {
            id: "default".into(),
            name: "default".into(),
            billing_multiplier: Some(1.0),
            enabled: Some(true),
            provider_credential_ids: members,
            ..Default::default()
        });
    }
    groups
}
