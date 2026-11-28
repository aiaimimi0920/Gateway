// ---------------------------------------------------------------------------
// Candidate queue building
//
// Takes a slice of raw [`RouteCandidate`]s, scores each one, applies the
// chosen selection strategy, and returns an ordered queue ready for the
// dispatch loop to try in order.
// ---------------------------------------------------------------------------

use std::collections::HashMap;

use rand::Rng;

use crate::balance::BalanceStatus;

use super::candidate::RouteCandidate;
use super::score::build_routing_score;

// ---------------------------------------------------------------------------
// Health snapshot type alias
// ---------------------------------------------------------------------------

/// A compact snapshot of a provider account's runtime health, keyed by
/// `provider_account_id`.
///
#[derive(Debug, Clone)]
pub struct HealthSnapshot {
    pub status: String,
    pub active_concurrency: usize,
    pub failure_count: u32,
    pub breaker_open: bool,
    pub balance_status: Option<BalanceStatus>,
}

// ---------------------------------------------------------------------------
// build_candidate_queue
// ---------------------------------------------------------------------------

/// Build an ordered candidate queue from `candidates`.
///
/// # Strategy
///
/// - `"priority_weighted"` (default) — sort by effective weight (base weight ×
///   routing score), highest first.
/// - `"round_robin"` — shuffle deterministically by insertion order, then sort
///   stable by priority tier only (no weight randomisation).
/// - `"random"` — shuffle fully at random.
///
/// In all strategies:
/// 1. Candidates with a circuit breaker open **or** currently in cooldown are
///    moved to the end of the queue.
/// 2. The sticky provider (if any) is promoted to the **front** of the queue
///    regardless of strategy, provided it is not blocked/in-cooldown.
///
/// # Parameters
/// - `candidates`          — unordered slice of resolved provider accounts.
/// - `selection_strategy`  — one of `"priority_weighted"`, `"round_robin"`,
///   `"random"`.
/// - `sticky_provider_id`  — if set, that provider is placed first.
/// - `health_snapshots`    — runtime health keyed by `provider_account_id`;
///   providers absent from this map are treated as perfectly healthy.
/// - `concurrency_limit`   — global concurrency ceiling forwarded to the scorer.
pub fn build_candidate_queue<'a>(
    candidates: &[RouteCandidate],
    selection_strategy: &str,
    sticky_provider_id: Option<&str>,
    health_snapshots: &HashMap<String, HealthSnapshot>,
    concurrency_limit: Option<usize>,
) -> Vec<RouteCandidate> {
    build_candidate_queue_with_latency(
        candidates,
        selection_strategy,
        sticky_provider_id,
        health_snapshots,
        concurrency_limit,
        None,
    )
}

/// Latency only breaks eligible equal-weight/equal-priority ties in the default
/// strategy. It cannot override health, quota, explicit strategy or stickiness.
pub fn build_candidate_queue_with_latency(
    candidates: &[RouteCandidate],
    selection_strategy: &str,
    sticky_provider_id: Option<&str>,
    health_snapshots: &HashMap<String, HealthSnapshot>,
    concurrency_limit: Option<usize>,
    latency: Option<(
        &super::latency::RoutingLatency,
        &crate::protocol::canonical::CanonicalRelayRequest,
    )>,
) -> Vec<RouteCandidate> {
    if candidates.is_empty() {
        return Vec::new();
    }

    // ── Score each candidate ──────────────────────────────────────────────

    struct Scored {
        candidate: RouteCandidate,
        effective_weight: f64,
        blocked: bool,  // circuit breaker open OR in cooldown
        excluded: bool, // hard-filtered (e.g. provider quota exhausted)
        latency_ms: f64,
    }

    let now = candidates
        .iter()
        .any(|c| c.cooldown_until.is_some())
        .then(chrono_now_rfc3339);

    let mut scored: Vec<Scored> = candidates
        .iter()
        .map(|c| {
            let mut candidate = c.clone();
            let snap = health_snapshots.get(c.runtime_subject_id());

            let (active_concurrency, failure_count, breaker_open, status, balance_status) =
                match snap {
                    Some(snapshot) => (
                        snapshot.active_concurrency,
                        snapshot.failure_count,
                        snapshot.breaker_open,
                        snapshot.status.as_str(),
                        snapshot.balance_status.as_ref(),
                    ),
                    None => (0usize, c.failure_count, false, "active", None),
                };

            let quota_exhausted = balance_status
                .as_ref()
                .is_some_and(|balance| balance.is_unavailable);

            let routing_score = build_routing_score(
                status,
                failure_count,
                breaker_open,
                active_concurrency,
                concurrency_limit,
                balance_status,
            );

            if quota_exhausted {
                candidate.routing_score = Some(0.0);
                candidate.routing_health_weight = Some(routing_score.health_weight);
                candidate.routing_capacity_weight = Some(routing_score.capacity_weight);
                candidate.routing_degraded = Some(true);
                candidate.routing_breaker_open = Some(breaker_open);
                candidate.routing_degradation_reasons = routing_score.degradation_reasons.clone();

                return Scored {
                    candidate,
                    effective_weight: 0.0,
                    blocked: false,
                    excluded: true,
                    latency_ms: super::latency::NEUTRAL_LATENCY_MS,
                };
            };

            let in_cooldown = now
                .as_deref()
                .is_some_and(|now_str| c.is_in_cooldown(now_str));
            let blocked = breaker_open || in_cooldown || routing_score.score <= 0.0;

            candidate.routing_score = Some(routing_score.score);
            candidate.routing_health_weight = Some(routing_score.health_weight);
            candidate.routing_capacity_weight = Some(routing_score.capacity_weight);
            candidate.routing_degraded = Some(routing_score.degraded);
            candidate.routing_breaker_open = Some(breaker_open);
            candidate.routing_degradation_reasons = routing_score.degradation_reasons.clone();

            let effective_weight = if blocked {
                0.0
            } else {
                (c.weight as f64) * routing_score.score
            };

            Scored {
                candidate,
                effective_weight,
                blocked,
                excluded: false,
                latency_ms: if blocked || matches!(selection_strategy, "random" | "round_robin") {
                    super::latency::NEUTRAL_LATENCY_MS
                } else {
                    latency
                        .and_then(|(samples, req)| {
                            super::latency::LatencyKey::for_request(c, req)
                                .and_then(|key| samples.estimate_ms(&key))
                        })
                        .unwrap_or(super::latency::NEUTRAL_LATENCY_MS)
                },
            }
        })
        .collect();

    // ── Apply selection strategy ──────────────────────────────────────────

    match selection_strategy {
        "round_robin" => {
            scored.retain(|item| !item.excluded);
            // Sort healthy candidates by priority (descending), blocked to end.
            scored.sort_by(|a, b| match (a.blocked, b.blocked) {
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                _ => b.candidate.priority.cmp(&a.candidate.priority),
            });
            // Rotate within each contiguous equal-priority slice of healthy candidates.
            let healthy_len = scored.iter().take_while(|s| !s.blocked).count();
            if healthy_len > 1 {
                let mut start = 0;
                while start < healthy_len {
                    let prio = scored[start].candidate.priority;
                    let mut end = start + 1;
                    while end < healthy_len && scored[end].candidate.priority == prio {
                        end += 1;
                    }
                    let group_len = end - start;
                    if group_len > 1 {
                        use std::hash::{Hash, Hasher};
                        let mut key = std::collections::hash_map::DefaultHasher::new();
                        prio.hash(&mut key);
                        for item in &scored[start..end] {
                            let c = &item.candidate;
                            (
                                &c.provider_account_id,
                                &c.provider_credential_id,
                                &c.upstream_model,
                            )
                                .hash(&mut key);
                        }
                        let tick = next_round_robin(key.finish());
                        scored[start..end].rotate_left(tick % group_len);
                    }
                    start = end;
                }
            }
        }
        "random" => {
            let mut rng = rand::thread_rng();
            // Separate healthy from blocked, shuffle healthy, append blocked.
            let (mut healthy, blocked_list): (Vec<Scored>, Vec<Scored>) = scored
                .into_iter()
                .filter(|scored| !scored.excluded)
                .partition(|s| !s.blocked);
            // Fisher-Yates via rand
            for i in (1..healthy.len()).rev() {
                let j = rng.gen_range(0..=i);
                healthy.swap(i, j);
            }
            healthy.extend(blocked_list);
            scored = healthy;
        }
        // "priority_weighted" is the default for any unknown strategy value
        _ => {
            // Sort by effective_weight descending; within equal weight, higher
            // priority wins; blocked candidates sink to the end.
            scored.sort_by(|a, b| match (a.blocked, b.blocked) {
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                _ => b
                    .effective_weight
                    .partial_cmp(&a.effective_weight)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.candidate.priority.cmp(&a.candidate.priority))
                    .then_with(|| {
                        if a.blocked || b.blocked {
                            std::cmp::Ordering::Equal
                        } else {
                            a.latency_ms.total_cmp(&b.latency_ms)
                        }
                    }),
            });
        }
    }

    // ── Sticky provider promotion ─────────────────────────────────────────

    let mut queue: Vec<Scored> = scored
        .into_iter()
        .filter(|scored| !scored.excluded)
        .collect();

    if let Some(sticky_id) = sticky_provider_id {
        if let Some(pos) = queue
            .iter()
            .position(|entry| !entry.blocked && entry.candidate.provider_account_id == sticky_id)
        {
            // Only promote if the sticky candidate is not in a blocked position
            // (blocked candidates are already at the end; leaving them there is
            // intentional — the sticky hint should not force a broken provider).
            if pos != 0 {
                let sticky = queue.remove(pos);
                queue.insert(0, sticky);
            }
        }
    }

    queue.into_iter().map(|entry| entry.candidate).collect()
}

// Key by eligible tier rather than by request, and cap memory across config churn
// without global mutex contention or full-map wipeouts.
fn next_round_robin(key: u64) -> usize {
    const MAX_CURSORS: usize = 4_096;
    static CURSORS: std::sync::LazyLock<dashmap::DashMap<u64, std::sync::atomic::AtomicUsize>> =
        std::sync::LazyLock::new(Default::default);
    if let Some(cursor) = CURSORS.get(&key) {
        return cursor.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    if CURSORS.len() >= MAX_CURSORS {
        let victims: Vec<u64> = CURSORS.iter().take(64).map(|entry| *entry.key()).collect();
        for victim in victims {
            CURSORS.remove(&victim);
        }
    }
    CURSORS
        .entry(key)
        .or_insert_with(|| std::sync::atomic::AtomicUsize::new(0))
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

// ---------------------------------------------------------------------------
// Internal helper — current RFC 3339 timestamp (seconds resolution)
// ---------------------------------------------------------------------------

fn chrono_now_rfc3339() -> String {
    // We intentionally avoid pulling in `chrono` or `time` just for this.
    // std::time::SystemTime gives us seconds since UNIX epoch which is
    // sufficient for the lexicographic cooldown comparison.
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Format as a sortable RFC 3339-like string (UTC, seconds precision).
    let (y, mo, d, h, mi, s) = unix_to_ymdhms(secs);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, mo, d, h, mi, s)
}

/// Minimal UNIX timestamp → (year, month, day, hour, min, sec) converter.
/// Accurate for the range 2000-2100 which is all we need.
fn unix_to_ymdhms(mut secs: u64) -> (u64, u64, u64, u64, u64, u64) {
    let s = secs % 60;
    secs /= 60;
    let mi = secs % 60;
    secs /= 60;
    let h = secs % 24;
    let mut days = secs / 24;

    // Days since 1970-01-01 → calendar date using the proleptic Gregorian
    // calendar algorithm from https://howardhinnant.github.io/date_algorithms.html
    days += 719468; // shift epoch to 0000-03-01
    let era = days / 146097;
    let doe = days - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    (y, mo, d, h, mi, s)
}

#[cfg(test)]
mod tests;
