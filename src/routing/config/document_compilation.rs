//! Document compilation, effective identities and runtime fingerprints.

use super::*;

/// Convert a `RouteConfigYaml` into a `RouteConfigInner`.
pub(super) fn compile_yaml(config: RouteConfigYaml) -> Result<RouteConfigInner, anyhow::Error> {
    compile_yaml_with_fingerprints(config).map(|(inner, _)| inner)
}

pub(super) fn compile_yaml_with_fingerprints(
    config: RouteConfigYaml,
) -> Result<(RouteConfigInner, HashMap<String, String>), anyhow::Error> {
    cursor::validate_document(&config)?;
    cursor_remote::validate_document(&config)?;
    anyhow::ensure!(
        config
            .providers
            .iter()
            .filter_map(|p| p.site_health.as_ref())
            .map(crate::site_health::SiteHealthConfig::plan_count)
            .sum::<usize>()
            <= 64,
        "At most 64 independent site health monitors may be configured."
    );
    // The compiler has always assigned anonymous credentials by effective
    // `{provider_id}-cred-{index}` identity. Materialize that identity before
    // fingerprinting so a legacy raw document (`id: None`) and its first
    // strict console save (`id: Some(generated)`) reuse the same runtime state.
    let config = materialize_credential_ids(config);
    let groups = super::default_group::effective_groups(&config);
    for health in config
        .providers
        .iter()
        .filter_map(|p| p.site_health.as_ref())
    {
        for id in health.profiles.iter().flat_map(|p| &p.account_group_ids) {
            anyhow::ensure!(
                groups.iter().any(|g| g.id == *id),
                "Site health plan references an unknown local credential group"
            );
        }
    }
    let mut credential_groups_builder: HashMap<String, Vec<String>> = HashMap::new();
    for group in &groups {
        let group_key = format!("group:{}", group.id);
        let mut seen_members = HashSet::new();
        for cred_id in &group.provider_credential_ids {
            if seen_members.insert(cred_id.as_str()) {
                credential_groups_builder
                    .entry(cred_id.clone())
                    .or_default()
                    .push(group_key.clone());
            }
        }
    }
    let credential_groups: HashMap<String, Arc<[String]>> = credential_groups_builder
        .into_iter()
        .map(|(cred_id, group_keys)| (cred_id, Arc::from(group_keys)))
        .collect();

    let mut providers = Vec::with_capacity(config.providers.len());
    let mut provider_index = HashMap::with_capacity(config.providers.len());
    let mut fingerprints = HashMap::with_capacity(config.providers.len());
    for mut provider in config.providers {
        // Discovery reads the original snapshot document. A metadata-only refresh
        // must not replace live round-robin counters or token refresh state.
        for credential in &mut provider.credentials {
            credential.codex_catalog = None;
        }
        let substituted = subst_provider(provider);
        let fingerprint = provider_runtime_fingerprint(&substituted)?;
        let compiled = compile_provider(substituted)?;
        // Duplicate IDs are tolerated by legacy startup for compatibility, but
        // they are intentionally excluded from reuse because identity is
        // ambiguous in that case.
        fingerprints
            .entry(compiled.id.clone())
            .and_modify(|existing| *existing = String::new())
            .or_insert(fingerprint);
        provider_index.insert(compiled.id.clone(), providers.len());
        providers.push(compiled);
    }

    let aliases = config.aliases;
    let mut model_routes = config.model_routes;
    let model_pool = model_pool::compile(&mut providers, &mut model_routes, &aliases)?;

    // Pre-compute normalized alias maps at load time (zero per-request allocation).
    // Ambiguous normalized keys are rejected instead of depending on HashMap order.
    let normalized_entries = normalized_alias_entries(&aliases)?;
    let normalized_aliases: HashMap<String, String> = normalized_entries.iter().cloned().collect();
    let sorted_normalized_keys = normalized_entries;

    Ok((
        RouteConfigInner {
            providers,
            provider_index,
            credential_groups,
            model_routes,
            model_pool,
            aliases,
            normalized_aliases,
            sorted_normalized_keys,
        },
        fingerprints,
    ))
}

fn provider_runtime_fingerprint(config: &ProviderConfigYaml) -> Result<String, anyhow::Error> {
    let value = serde_json::to_value(config)?;
    let canonical = canonical_json_value(value);
    let bytes = serde_json::to_vec(&canonical)?;
    let mut digest = Sha256::new();
    digest.update(bytes);
    Ok(hex::encode(digest.finalize()))
}

fn canonical_json_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by(|left, right| left.0.cmp(&right.0));
            let mut sorted = serde_json::Map::new();
            for (key, value) in entries {
                sorted.insert(key, canonical_json_value(value));
            }
            Value::Object(sorted)
        }
        Value::Array(values) => {
            Value::Array(values.into_iter().map(canonical_json_value).collect())
        }
        value => value,
    }
}

pub(crate) fn compile_route_document(
    document: RouteConfigYaml,
) -> Result<RouteConfigInner, anyhow::Error> {
    compile_yaml(document)
}

pub(crate) fn effective_credential_id<'a>(
    provider_id: &str,
    index: usize,
    credential: &'a ProviderCredentialYaml,
) -> std::borrow::Cow<'a, str> {
    credential
        .id
        .as_deref()
        .map(std::borrow::Cow::Borrowed)
        .unwrap_or_else(|| std::borrow::Cow::Owned(format!("{provider_id}-cred-{index}")))
}

pub(crate) fn provider_default_account_id(provider_id: &str) -> String {
    format!("{provider_id}::default")
}
