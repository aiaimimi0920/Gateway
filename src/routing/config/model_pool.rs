//! Project known model identities into a snapshot without rewriting credential catalogues.
use super::*;
use regex::Regex;
use std::sync::LazyLock;

mod targets;
#[cfg(test)]
mod tests;

impl RouteConfigSnapshot {
    pub(crate) fn availability_id<'a>(&'a self, raw: &'a str) -> &'a str {
        self.compiled().model_pool.public(raw)
    }

    pub(crate) fn availability_catalog(&self) -> &std::collections::BTreeSet<String> {
        self.availability_catalog.get_or_init(|| {
            self.model_inventory_for_admission()
                .into_iter()
                .filter_map(|m| {
                    let id = self.availability_id(&m.id);
                    let target = self.availability_target(id)?;
                    self.has_text_target(&target).then(|| id.to_owned())
                })
                .collect()
        })
    }

    // Explicit provider maps and manually grouped pools may have arbitrary public names.
    // Prefer the declared targets over the label; dispatch still checks each actual wire ID.
    fn has_text_target(&self, target: &str) -> bool {
        use crate::model_availability::text_model;
        let mut mapped = false;
        for provider in &self.compiled().providers {
            let targets = provider
                .model_map
                .get(target)
                .into_iter()
                .chain(provider.model_map_targets.get(target).into_iter().flatten())
                .chain(provider.pool_targets.get(target).into_iter().flatten());
            for native in targets {
                mapped = true;
                if text_model(native) {
                    return true;
                }
            }
        }
        !mapped && text_model(target)
    }

    fn availability_target(&self, id: &str) -> Option<String> {
        let guard = self.compiled();
        let target = resolve_alias_inner(guard, id).unwrap_or_else(|| id.to_owned());
        (!model_fallback::is_model_disabled_by_route(guard, id)
            && !model_fallback::is_model_disabled_by_route(guard, &target))
        .then_some(target)
    }
}

#[derive(Deserialize)]
struct Rules {
    families: Vec<String>,
    versions: Vec<(String, String)>,
}

static RULES: LazyLock<(Vec<Regex>, Vec<(Regex, String)>)> = LazyLock::new(|| {
    let rules: Rules = serde_json::from_str(include_str!("model_pool/identities.json"))
        .expect("bundled model identity rules");
    let regex = |s: String| Regex::new(&s).expect("bundled model identity pattern");
    (
        rules.families.into_iter().map(regex).collect(),
        rules
            .versions
            .into_iter()
            .map(|(s, replacement)| (regex(s), replacement))
            .collect(),
    )
});

fn automatic(raw: &str) -> String {
    if raw.len() > 256 {
        return raw.into();
    }
    let lower = raw.to_ascii_lowercase().replace('_', "-");
    for rule in &RULES.0 {
        if let Some(captures) = rule.captures(&lower) {
            let id = &captures[1];
            // Only the matched vendor namespace may be non-ASCII. Preserve the full
            // model suffix, including revision dates, and reject nested paths.
            if !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
            {
                break;
            }
            for (pattern, replacement) in &RULES.1 {
                if pattern.is_match(id) {
                    return pattern.replace(id, replacement.as_str()).into_owned();
                }
            }
            return id.into();
        }
    }
    raw.into()
}

// Never shorten YYMMDD by pattern alone. Only an explicit same-revision provider
// mapping can attest that a six-digit wire ID denotes the MMDD public revision.
fn mapped_revision(public: &str, native: &str) -> bool {
    let Some((base, date)) = public.rsplit_once('-') else {
        return false;
    };
    if !base.starts_with("deepseek-v")
        || date.len() != 4
        || !date.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let normalized = automatic(native);
    normalized.rsplit_once('-').is_some_and(|(prefix, full)| {
        prefix == base
            && full.len() == 6
            && full.ends_with(date)
            && full.bytes().all(|b| b.is_ascii_digit())
    })
}

#[derive(Default)]
pub(super) struct ModelPool {
    names: HashMap<String, String>,
    pub(super) variants: HashMap<String, Vec<String>>,
    // Only managed chains are exclusive: a wildcard or group fallback cannot undo a switch.
    managed: HashMap<String, HashSet<String>>,
    // Explicit route provider_ids before auto-discovered sources are appended.
    explicit_grants: HashMap<String, HashSet<String>>,
    ranks: HashMap<String, HashMap<String, usize>>,
}

impl ModelPool {
    pub(super) fn public<'a>(&'a self, raw: &'a str) -> &'a str {
        self.names.get(raw).map_or(raw, String::as_str)
    }

    pub(super) fn allows(&self, model: &str, provider: &str) -> bool {
        self.managed
            .get(model)
            .is_none_or(|ids| ids.contains(provider))
    }

    pub(super) fn managed(&self, model: &str) -> bool {
        self.managed.contains_key(model)
    }

    pub(super) fn explicit_grants(&self, model: &str) -> Option<&HashSet<String>> {
        self.explicit_grants.get(model)
    }
}

fn overrides(
    routes: &[ModelRoute],
    aliases: &HashMap<String, String>,
) -> anyhow::Result<HashMap<String, String>> {
    let mut names = HashMap::new();
    for route in routes {
        let Some(policy) = &route.pool else { continue };
        anyhow::ensure!(
            crate::provider_model_id::valid_structure(&route.pattern)
                && policy.members.len() <= 256
                && policy.disabled_provider_ids.len() <= 2048,
            "Invalid exact model pool policy"
        );
        let mut seen = HashSet::new();
        for id in &policy.disabled_provider_ids {
            anyhow::ensure!(
                !id.trim().is_empty()
                    && id.trim() == id
                    && !id.chars().any(char::is_control)
                    && seen.insert(id),
                "Invalid disabled model pool provider"
            );
        }
        for raw in &policy.members {
            anyhow::ensure!(
                crate::provider_model_id::valid_structure(raw)
                    && !aliases.contains_key(raw)
                    && !aliases.contains_key(&route.pattern)
                    && !search_tools::is_generic(raw)
                    && !search_tools::is_generic(&route.pattern)
                    && !search_tools::is_retired(raw)
                    && !search_tools::is_retired(&route.pattern)
                    && !cursor::local_auto::reserved(raw)
                    && !cursor::local_auto::reserved(&route.pattern)
                    && names.insert(raw.clone(), route.pattern.clone()).is_none(),
                "Invalid or conflicting model pool member"
            );
        }
    }
    for target in names.values() {
        anyhow::ensure!(
            names.get(target).is_none_or(|next| next == target),
            "Chained model pools are not supported"
        );
    }
    Ok(names)
}

pub(super) fn compile(
    providers: &mut [CompiledProvider],
    routes: &mut [ModelRoute],
    aliases: &HashMap<String, String>,
) -> anyhow::Result<ModelPool> {
    let mut pool = ModelPool::default();
    let manual = overrides(routes, aliases)?;
    let fixed: HashSet<_> = providers
        .iter()
        .flat_map(|p| p.model_map.keys().chain(p.model_map_targets.keys()))
        .chain(aliases.keys())
        .chain(manual.values())
        .collect();
    let wildcards: Vec<_> = routes
        .iter()
        .filter(|r| r.pattern.contains('*'))
        .map(|r| r.pattern.clone())
        .collect();
    let mut inventory = HashSet::new();
    let mut revisions = HashMap::new();
    for p in providers.iter() {
        inventory.extend(targets::declared(p));
        for (public, native) in &p.model_map {
            if mapped_revision(public, native) {
                revisions.insert(native, public);
            }
        }
    }
    inventory.extend(
        routes
            .iter()
            .filter(|r| !r.pattern.contains('*'))
            .map(|r| &r.pattern),
    );
    inventory.extend(manual.keys());
    for raw in inventory {
        let (id, is_manual) = if let Some(target) = manual.get(raw) {
            (target.clone(), true)
        } else {
            if fixed.contains(raw) {
                continue;
            }
            (
                revisions
                    .get(raw)
                    .map_or_else(|| automatic(raw), |id| (*id).clone()),
                false,
            )
        };
        // Never appropriate a user-defined alias as the public identity.
        // Wildcard boundaries guard automatic merges only; explicit manual members win.
        if raw != &id
            && !aliases.contains_key(&id)
            && (is_manual
                || !wildcards
                    .iter()
                    .any(|pattern| glob_match(pattern, raw) && !glob_match(pattern, &id)))
        {
            pool.names.insert(raw.clone(), id.clone());
            pool.variants.entry(id).or_default().push(raw.clone());
        }
    }
    let mut sources = HashMap::<String, Vec<String>>::new();
    for p in providers {
        let mut groups = HashMap::<String, BTreeSet<String>>::new();
        for raw in targets::declared(p) {
            let id = pool.public(raw);
            groups.entry(id.to_owned()).or_default().insert(raw.clone());
        }
        for (id, names) in groups {
            sources.entry(id.clone()).or_default().push(p.id.clone());
            if pool.variants.contains_key(&id)
                && !p.model_map.contains_key(&id)
                && !p.model_map_targets.contains_key(&id)
            {
                let mut names: Vec<_> = names.into_iter().collect();
                names.sort_by_key(|n| n != &id);
                p.pool_targets.insert(id, names);
            }
        }
    }
    let mut exact = HashMap::<String, Vec<usize>>::new();
    let mut pinned = HashSet::new();
    for (i, route) in routes.iter_mut().enumerate() {
        if !route.pattern.contains('*') {
            if route.pool.is_some() && route.pattern == pool.public(&route.pattern) {
                pinned.insert(i);
            }
            route.pattern = pool.public(&route.pattern).to_owned();
            exact.entry(route.pattern.clone()).or_default().push(i);
        }
    }
    for (model, mut indices) in exact {
        // A newly discovered native spelling must not jump ahead of the operator's chain.
        indices.sort_by_key(|&i| (!pinned.contains(&i), std::cmp::Reverse(routes[i].priority)));
        let mut order = Vec::new();
        let mut seen = HashSet::new();
        let mut disabled = HashSet::new();
        let mut managed = pool.variants.contains_key(&model);
        for &i in &indices {
            let r = &routes[i];
            if let Some(policy) = &r.pool {
                managed = true;
                disabled.extend(policy.disabled_provider_ids.iter().cloned());
            }
            if r.enabled {
                order.extend(
                    r.provider_ids
                        .iter()
                        .filter(|id| seen.insert((*id).clone()))
                        .cloned(),
                );
            }
        }
        if managed {
            let mut explicit: HashSet<String> = order.iter().cloned().collect();
            if routes[indices[0]].provider_ids.is_empty()
                && routes[indices[0]].fallback_model.is_some()
            {
                order.clear();
                explicit.clear();
            }
            if !order.is_empty() {
                for id in sources.remove(&model).unwrap_or_default() {
                    if seen.insert(id.clone()) {
                        order.push(id);
                    }
                }
            }
            order.retain(|id| !disabled.contains(id));
            explicit.retain(|id| !disabled.contains(id));
            let enabled = indices.iter().all(|&i| routes[i].enabled);
            for &i in &indices {
                routes[i].provider_ids.clear();
                if !enabled {
                    routes[i].enabled = false;
                }
            }
            if enabled {
                routes[indices[0]].provider_ids.clone_from(&order);
            } else {
                order.clear();
                explicit.clear();
            }
            pool.explicit_grants.insert(model.clone(), explicit);
            pool.managed
                .insert(model.clone(), order.iter().cloned().collect());
            // Plain exact routes still participate in affinity and smart routing.
            // Only managed chains override those preferences with a fixed rank.
            pool.ranks.insert(
                model,
                order
                    .into_iter()
                    .enumerate()
                    .map(|(i, id)| (id, i))
                    .collect(),
            );
        }
    }
    Ok(pool)
}

impl RouteConfigSnapshot {
    pub(crate) fn permitted_pool_id(&self, public: &str, allowed: &[String]) -> Option<String> {
        if allowed.iter().any(|id| id == public) {
            return Some(public.into());
        }
        let pool = &self.compiled().model_pool;
        allowed
            .iter()
            .find(|raw| pool.public(raw) == public)
            .cloned()
    }

    pub(crate) fn permitted_pool_ids(&self, public: &str, allowed: &[String]) -> Vec<String> {
        let pool = &self.compiled().model_pool;
        let mut seen = HashSet::new();
        let mut matched = Vec::new();
        if allowed.iter().any(|id| id == public) && seen.insert(public.to_owned()) {
            matched.push(public.to_owned());
        }
        for raw in allowed {
            if pool.public(raw) == public && seen.insert(raw.clone()) {
                matched.push(raw.clone());
            }
        }
        matched
    }

    pub(crate) fn pool_order(&self, requested: &str, hop: u8) -> Option<&HashMap<String, usize>> {
        let guard = self.compiled();
        let mut id = resolve_alias_inner(guard, requested).unwrap_or_else(|| requested.into());
        for _ in 0..hop {
            let next = model_fallback::next_fallback_model(guard, &id)?;
            id = resolve_alias_inner(guard, next).unwrap_or_else(|| next.into());
        }
        guard.model_pool.ranks.get(&id)
    }
}
