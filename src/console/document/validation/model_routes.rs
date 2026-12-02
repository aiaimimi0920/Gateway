//! Validation for `model_routes` entries, including `fallback_model` syntax and
//! directed-graph cycle detection across exact routes, wildcard routes, and aliases.

use super::RouteConfigDiagnostics;
use crate::routing::config::{glob_match, ModelRoute};
use std::collections::{HashMap, HashSet};

pub(super) fn validate_model_routes(
    routes: &[ModelRoute],
    aliases: &HashMap<String, String>,
    known_providers: &HashSet<&str>,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    for (route_index, route) in routes.iter().enumerate() {
        let route_path = format!("/model_routes/{route_index}");
        let trimmed_pattern = route.pattern.trim();
        if trimmed_pattern.is_empty() {
            diagnostics.push_error(
                "route_pattern_empty",
                format!("{route_path}/pattern"),
                "route pattern must not be empty",
            );
        }

        let has_non_empty_fallback = match &route.fallback_model {
            None => false,
            Some(raw_target) => {
                let trimmed_target = raw_target.trim();
                if trimmed_target.is_empty() {
                    diagnostics.push_error(
                        "route_fallback_model_empty",
                        format!("{route_path}/fallback_model"),
                        "fallback model must not be empty when present",
                    );
                    false
                } else {
                    if trimmed_target != raw_target || raw_target.chars().any(char::is_control) {
                        diagnostics.push_error(
                            "route_fallback_model_whitespace",
                            format!("{route_path}/fallback_model"),
                            "fallback model must not contain leading/trailing whitespace or control characters",
                        );
                    }
                    if trimmed_target.contains('*') {
                        diagnostics.push_error(
                            "route_fallback_model_wildcard",
                            format!("{route_path}/fallback_model"),
                            "fallback model must be an exact model identifier, not a wildcard pattern",
                        );
                    }
                    true
                }
            }
        };

        if route.provider_ids.is_empty() && !has_non_empty_fallback {
            diagnostics.push_error(
                "route_provider_ids_empty",
                format!("{route_path}/provider_ids"),
                "route must reference at least one provider or a fallback_model",
            );
        }

        for (provider_index, provider_id) in route.provider_ids.iter().enumerate() {
            if !known_providers.contains(provider_id.as_str()) {
                diagnostics.push_error(
                    "route_provider_unknown",
                    format!("{route_path}/provider_ids/{provider_index}"),
                    format!("route references unknown provider '{provider_id}'"),
                );
            }
        }
    }

    collect_fallback_cycle_diagnostics(routes, aliases, diagnostics);
}

fn resolve_alias_bounded(model: &str, aliases: &HashMap<String, String>) -> String {
    let mut current = model.trim();
    let mut visited = HashSet::<&str>::new();
    visited.insert(current);
    for _ in 0..16 {
        let next = aliases
            .get(current)
            .or_else(|| {
                aliases
                    .iter()
                    .find(|(k, _)| k.trim().eq_ignore_ascii_case(current))
                    .map(|(_, v)| v)
            })
            .map(|value| value.trim())
            .filter(|value| !value.is_empty());
        let Some(target) = next else {
            break;
        };
        if !visited.insert(target) {
            break;
        }
        current = target;
    }
    current.to_owned()
}

fn next_fallback_for_model<'a>(routes: &'a [ModelRoute], resolved_model: &str) -> Option<&'a str> {
    let mut matching: Vec<&ModelRoute> = routes
        .iter()
        .filter(|route| {
            let pattern = route.pattern.trim();
            !pattern.is_empty() && glob_match(pattern, resolved_model)
        })
        .collect();
    if matching.is_empty() || matching.iter().all(|route| !route.enabled) {
        return None;
    }
    matching.sort_by(|left, right| right.priority.cmp(&left.priority));
    matching
        .into_iter()
        .filter(|route| route.enabled)
        .find_map(|route| {
            route
                .fallback_model
                .as_deref()
                .map(str::trim)
                .filter(|target| !target.is_empty() && !target.contains('*'))
        })
}

fn collect_fallback_cycle_diagnostics(
    routes: &[ModelRoute],
    aliases: &HashMap<String, String>,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    let mut reported_cycles = HashSet::<String>::new();

    for (route_index, route) in routes.iter().enumerate() {
        let pattern = route.pattern.trim();
        let Some(first_target) = route
            .fallback_model
            .as_deref()
            .map(str::trim)
            .filter(|target| !target.is_empty() && !target.contains('*'))
        else {
            continue;
        };
        if pattern.is_empty() {
            continue;
        }

        let first_canonical = resolve_alias_bounded(first_target, aliases);
        let pattern_canonical = if pattern.contains('*') {
            pattern.to_owned()
        } else {
            resolve_alias_bounded(pattern, aliases)
        };

        // Direct self-loop (`a -> a`, alias-equivalent `a -> alias_to_a`, or `gpt-* -> gpt-5.4`).
        if pattern == first_target
            || pattern_canonical == first_canonical
            || glob_match(pattern, first_target)
            || glob_match(pattern, &first_canonical)
        {
            diagnostics.push_error(
                "route_fallback_cycle",
                format!("/model_routes/{route_index}/fallback_model"),
                format!("model fallback cycle detected: {pattern} -> {first_target}"),
            );
            continue;
        }

        let mut chain = vec![pattern.to_owned(), first_target.to_owned()];
        let mut positions = HashMap::<String, usize>::new();
        positions.insert(pattern_canonical.clone(), 0);
        positions.insert(first_canonical.clone(), 1);

        let mut cursor_canonical = first_canonical;
        while let Some(next_raw) = next_fallback_for_model(routes, &cursor_canonical) {
            let next_canonical = resolve_alias_bounded(next_raw, aliases);
            chain.push(next_raw.to_owned());
            if next_raw == pattern
                || next_canonical == pattern_canonical
                || glob_match(pattern, next_raw)
                || glob_match(pattern, &next_canonical)
            {
                let mut normalized = chain[..chain.len() - 1].to_vec();
                normalized.sort();
                let sig = normalized.join("\0");
                if reported_cycles.insert(sig) {
                    diagnostics.push_error(
                        "route_fallback_cycle",
                        format!("/model_routes/{route_index}/fallback_model"),
                        format!("model fallback cycle detected: {}", chain.join(" -> ")),
                    );
                }
                break;
            }
            if let Some(pos) = positions.get(&next_canonical).copied() {
                let mut normalized = chain[pos..chain.len() - 1].to_vec();
                normalized.sort();
                let sig = normalized.join("\0");
                if reported_cycles.insert(sig) {
                    diagnostics.push_error(
                        "route_fallback_cycle",
                        format!("/model_routes/{route_index}/fallback_model"),
                        format!(
                            "model fallback cycle detected: {}",
                            chain[pos..].join(" -> ")
                        ),
                    );
                }
                break;
            }
            positions.insert(next_canonical.clone(), chain.len() - 1);
            cursor_canonical = next_canonical;
        }
    }
}
