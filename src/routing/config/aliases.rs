//! Glob matching and deterministic model alias normalization/resolution.

use super::*;

/// Returns `true` if `model` matches `pattern`.
///
/// Pattern rules (evaluated in order):
/// 1. `"*"` — matches everything.
/// 2. If the pattern starts and ends with `"*"` (with no interior `"*"`) → substring match.
/// 3. If the pattern ends with `"*"` → prefix match on `pattern[..len-1]`.
/// 4. If the pattern starts with `"*"` → suffix match on `pattern[1..]`.
/// 5. Otherwise → exact match.
pub(crate) fn glob_match(pattern: &str, model: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(inner) = pattern
        .strip_prefix('*')
        .and_then(|rest| rest.strip_suffix('*'))
    {
        if !inner.contains('*') {
            return model.contains(inner);
        }
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return model.starts_with(prefix);
    }
    if let Some(suffix) = pattern.strip_prefix('*') {
        return model.ends_with(suffix);
    }
    pattern == model
}

/// Stack-backed normalized model name for the common ASCII <= 128-byte fast path.
enum NormalizedModelName {
    Inline { buf: [u8; 128], len: usize },
    Heap(String),
}

impl NormalizedModelName {
    #[inline]
    fn new(name: &str) -> Self {
        if name.is_ascii() && name.len() <= 128 {
            let mut buf = [0u8; 128];
            let mut len = 0;
            for &b in name.as_bytes() {
                if b != b'-' && b != b'.' && b != b'_' {
                    buf[len] = b.to_ascii_lowercase();
                    len += 1;
                }
            }
            Self::Inline { buf, len }
        } else {
            Self::Heap(normalize_model_name(name))
        }
    }

    #[inline]
    fn as_str(&self) -> &str {
        match self {
            Self::Inline { buf, len } => std::str::from_utf8(&buf[..*len]).unwrap_or_default(),
            Self::Heap(value) => value.as_str(),
        }
    }
}

pub(crate) fn normalized_alias_conflicts(
    aliases: &HashMap<String, String>,
) -> Vec<(String, String, String, String)> {
    let mut source: Vec<(&String, &String)> = aliases.iter().collect();
    source.sort_by(|left, right| left.0.cmp(right.0));
    let mut seen = HashMap::<String, (String, String)>::new();
    let mut conflicts = Vec::new();
    for (key, target) in source {
        let normalized = normalize_model_name(key);
        if let Some((first_key, first_target)) = seen.get(&normalized) {
            if first_target != target {
                conflicts.push((
                    normalized,
                    first_key.clone(),
                    key.clone(),
                    format!("{first_target} vs {target}"),
                ));
            }
        } else {
            seen.insert(normalized, (key.clone(), target.clone()));
        }
    }
    conflicts
}

pub(super) fn normalized_alias_entries(
    aliases: &HashMap<String, String>,
) -> Result<Vec<(String, String)>, anyhow::Error> {
    if let Some((normalized, first_key, second_key, targets)) =
        normalized_alias_conflicts(aliases).into_iter().next()
    {
        return Err(anyhow::anyhow!(
            "normalized alias collision for '{normalized}' between '{first_key}' and '{second_key}' ({targets})"
        ));
    }

    let mut entries = HashMap::<String, String>::new();
    for (key, target) in aliases {
        entries.insert(normalize_model_name(key), target.clone());
    }
    let mut entries: Vec<(String, String)> = entries.into_iter().collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(entries)
}

pub(super) fn resolve_alias_inner(guard: &RouteConfigInner, model: &str) -> Option<String> {
    // Reserved tool pools must not be captured by fuzzy aliases or a single vendor alias.
    if super::search_tools::is_generic(model) {
        return None;
    }
    if let Some(target) = guard.aliases.get(model) {
        return Some(guard.model_pool.public(target).to_owned());
    }
    let public = guard.model_pool.public(model);
    if public != model {
        return Some(public.to_owned());
    }
    if guard.model_pool.variants.contains_key(model) {
        return None;
    }

    if let Some(target) = resolve_legacy_search_route_model_alias(model) {
        return Some(target.to_string());
    }

    let norm_input = NormalizedModelName::new(model);
    let norm_str = norm_input.as_str();
    if let Some(target) = guard.normalized_aliases.get(norm_str) {
        return Some(guard.model_pool.public(target).to_owned());
    }

    if norm_str.len() >= 3 {
        let keys = &guard.sorted_normalized_keys;
        let start = keys.partition_point(|(k, _)| k.as_str() < norm_str);
        let mut best: Option<&str> = None;
        for (k, v) in &keys[start..] {
            if k.starts_with(norm_str) {
                best = Some(v.as_str());
                break;
            } else {
                break;
            }
        }
        if let Some(target) = best {
            return Some(guard.model_pool.public(target).to_owned());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_substring_and_normalized_stack_fast_path_preserve_semantics() {
        assert!(glob_match("*sonnet*", "claude-3-7-sonnet-latest"));
        assert!(glob_match("*sonnet*", "sonnet"));
        assert!(!glob_match("*sonnet*", "claude-opus-4"));
        assert_eq!(
            NormalizedModelName::new("Claude-Opus_4.6").as_str(),
            "claudeopus46"
        );
        let long_name = format!("Model-{}-End", "A_b.".repeat(40));
        assert_eq!(
            NormalizedModelName::new(&long_name).as_str(),
            normalize_model_name(&long_name)
        );
    }
}
