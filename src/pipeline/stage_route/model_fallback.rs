//! Hop-partitioned candidate filtering and queue assembly so fallback-model
//! candidates (`model_fallback_hop >= 1`) never sort ahead of primary candidates.

use std::collections::HashMap;

use crate::protocol::{canonical::CanonicalRelayRequest, mimo, opencode};
use crate::routing::{
    candidate::RouteCandidate,
    config::RouteAccountGroupConstraint,
    latency::RoutingLatency,
    queue::{build_candidate_queue_with_latency, HealthSnapshot},
};

pub(super) fn filter_hop0_and_plan_boundaries(
    hop0_constraint: &RouteAccountGroupConstraint,
    candidates: Vec<RouteCandidate>,
) -> Vec<RouteCandidate> {
    let mut by_hop = partition_by_hop(
        candidates
            .into_iter()
            .filter(|cand| cand.model_fallback_hop > 0 || hop0_constraint.allows_candidate(cand))
            .collect(),
    );
    for (_, group) in &mut by_hop {
        if mimo::has_plan(group) {
            group.retain(mimo::not_metered);
        }
        if opencode::has_go_plan(group) {
            group.retain(opencode::not_metered);
        }
    }
    by_hop.into_iter().flat_map(|(_, group)| group).collect()
}

pub(super) fn build_hop_partitioned_queue(
    candidates: &[RouteCandidate],
    selection_strategy: &str,
    hop0_sticky_provider_id: Option<&str>,
    health_snapshots: &HashMap<String, HealthSnapshot>,
    concurrency_limit: Option<usize>,
    latency: Option<(&RoutingLatency, &CanonicalRelayRequest)>,
) -> Vec<RouteCandidate> {
    if candidates.iter().all(|cand| cand.model_fallback_hop == 0) {
        return build_candidate_queue_with_latency(
            candidates,
            selection_strategy,
            hop0_sticky_provider_id,
            health_snapshots,
            concurrency_limit,
            latency,
        );
    }
    let groups = partition_by_hop(candidates.to_vec());
    let mut result = Vec::with_capacity(candidates.len());
    for (hop, group) in groups {
        let sticky = (hop == 0).then_some(hop0_sticky_provider_id).flatten();
        result.extend(build_candidate_queue_with_latency(
            &group,
            selection_strategy,
            sticky,
            health_snapshots,
            concurrency_limit,
            latency,
        ));
    }
    result
}

fn partition_by_hop(candidates: Vec<RouteCandidate>) -> Vec<(u8, Vec<RouteCandidate>)> {
    let mut groups: Vec<(u8, Vec<RouteCandidate>)> = Vec::new();
    for cand in candidates {
        if let Some((_, list)) = groups
            .iter_mut()
            .find(|(hop, _)| *hop == cand.model_fallback_hop)
        {
            list.push(cand);
        } else {
            groups.push((cand.model_fallback_hop, vec![cand]));
        }
    }
    groups.sort_by_key(|(hop, _)| *hop);
    groups
}
