//! Multi-hop `ModelRoute.fallback_model` resolution with cycle detection,
//! hard hop cap, and per-hop entitlement-pool model scoping.

use super::*;

pub const MAX_MODEL_FALLBACK_HOPS: usize = 4;

pub(super) fn is_model_disabled_by_route(guard: &RouteConfigInner, resolved_model: &str) -> bool {
    let mut matching: Vec<&ModelRoute> = guard
        .model_routes
        .iter()
        .filter(|route| {
            let pattern = route.pattern.trim();
            !pattern.is_empty() && glob_match(pattern, resolved_model)
        })
        .collect();
    if matching.is_empty() {
        return false;
    }
    if matching.iter().all(|route| !route.enabled) {
        return true;
    }
    matching.sort_by(|left, right| right.priority.cmp(&left.priority));
    if let Some(top_exact) = matching
        .iter()
        .find(|route| route.pattern.trim() == resolved_model)
    {
        if !top_exact.enabled {
            let highest_enabled = matching
                .iter()
                .filter(|route| route.enabled)
                .map(|route| route.priority)
                .max();
            if highest_enabled.is_none_or(|prio| prio < top_exact.priority) {
                return true;
            }
        }
    }
    false
}

pub(super) fn next_fallback_model<'a>(
    guard: &'a RouteConfigInner,
    resolved_model: &str,
) -> Option<&'a str> {
    if is_model_disabled_by_route(guard, resolved_model) {
        return None;
    }
    let mut matching: Vec<&ModelRoute> = guard
        .model_routes
        .iter()
        .filter(|route| {
            let pattern = route.pattern.trim();
            !pattern.is_empty() && glob_match(pattern, resolved_model)
        })
        .collect();
    if matching.is_empty() {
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

pub(super) fn resolve_candidates_with_model_fallback(
    guard: &RouteConfigInner,
    model: Option<&str>,
    constraint: Option<&RouteAccountGroupConstraint>,
    fallback_allowed_ids: Option<&HashSet<String>>,
    admission: candidates::Admission<'_>,
    authorized_group_fallback: bool,
    preferred: Option<&(String, String)>,
) -> CandidateResolution {
    let hop0_allowed_cow =
        constraint.and_then(|value| value.allowed_accounts_for_model(guard, model));
    let hop0_allowed = hop0_allowed_cow.as_deref().or(fallback_allowed_ids);

    let Some(requested_raw) = model.map(str::trim).filter(|value| !value.is_empty()) else {
        return candidates::resolve_candidates_filtered(
            guard,
            model,
            hop0_allowed,
            admission,
            authorized_group_fallback,
            preferred,
        );
    };

    let hop0_alias = resolve_alias_inner(guard, requested_raw);
    let hop0_resolved = hop0_alias.as_deref().unwrap_or(requested_raw);

    // Explicit disable on the requested model must reject immediately, never bypass via fallback.
    if is_model_disabled_by_route(guard, hop0_resolved)
        || constraint.is_some_and(|c| c.is_model_disabled(guard, Some(requested_raw)))
    {
        return candidates::resolve_candidates_filtered(
            guard,
            Some(requested_raw),
            hop0_allowed,
            admission,
            authorized_group_fallback,
            preferred,
        );
    }

    let mut hop0 = candidates::resolve_candidates_filtered_with_rotation(
        guard,
        Some(requested_raw),
        hop0_allowed,
        admission,
        authorized_group_fallback,
        preferred,
        true,
    );

    let Some(mut next_target) = next_fallback_model(guard, hop0_resolved) else {
        return hop0;
    };

    let mut visited = HashSet::<String>::new();
    visited.insert(requested_raw.to_owned());
    visited.insert(hop0_resolved.to_owned());

    let mut all_candidates = std::mem::take(&mut hop0.candidates);
    let mut rejected_candidates = std::mem::take(&mut hop0.rejected_candidates);
    let mut explicit_ids = Vec::<String>::new();
    let mut explicit_seen = HashSet::<String>::new();
    let mut push_explicit = |id: &str| {
        if explicit_seen.insert(id.to_owned()) {
            explicit_ids.push(id.to_owned());
        }
    };
    if let Some(ids) = &hop0.explicit_provider_ids {
        for id in ids {
            push_explicit(id);
        }
    }
    for cand in &all_candidates {
        push_explicit(&cand.provider_account_id);
    }

    let mut traversed_any_hop = false;

    for hop in 1..=MAX_MODEL_FALLBACK_HOPS {
        let next_alias = resolve_alias_inner(guard, next_target);
        let next_resolved = next_alias.as_deref().unwrap_or(next_target);
        if visited.contains(next_target) || visited.contains(next_resolved) {
            break;
        }
        visited.insert(next_target.to_owned());
        visited.insert(next_resolved.to_owned());

        if is_model_disabled_by_route(guard, next_resolved)
            || constraint.is_some_and(|c| c.is_model_disabled(guard, Some(next_target)))
            || search_tools::is_retired(next_resolved)
        {
            break;
        }

        traversed_any_hop = true;
        let hop_allowed_cow =
            constraint.and_then(|c| c.allowed_accounts_for_model(guard, Some(next_target)));
        let hop_allowed = hop_allowed_cow.as_deref().or(fallback_allowed_ids);
        let rotate_first = all_candidates.is_empty();
        let hop_res = candidates::resolve_candidates_filtered_with_rotation(
            guard,
            Some(next_target),
            hop_allowed,
            admission,
            authorized_group_fallback,
            None,
            rotate_first,
        );
        if let Some(ids) = &hop_res.explicit_provider_ids {
            for id in ids {
                push_explicit(id);
            }
        }
        for mut cand in hop_res.candidates {
            cand.model_fallback_hop = hop as u8;
            if cand.model_alias.is_none() {
                cand.model_alias = Some(requested_raw.to_owned());
            }
            push_explicit(&cand.provider_account_id);
            all_candidates.push(cand);
        }
        rejected_candidates.extend(hop_res.rejected_candidates);

        let Some(following) = next_fallback_model(guard, next_resolved) else {
            break;
        };
        next_target = following;
    }

    if all_candidates.len() > 64 {
        all_candidates.truncate(64);
    }

    CandidateResolution {
        candidates: all_candidates,
        explicit_provider_ids: if traversed_any_hop {
            Some(explicit_ids)
        } else {
            hop0.explicit_provider_ids
        },
        rejected_candidates,
    }
}
