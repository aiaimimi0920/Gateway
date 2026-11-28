//! Per-runtime advisory latency, never an authorization or health-state owner.
//! Sharded DashMap reads avoid global lock contention while bounding capacity and TTL.
use std::time::{Duration, Instant};

use dashmap::DashMap;
use parking_lot::Mutex;

use super::candidate::RouteCandidate;
use crate::protocol::canonical::CanonicalRelayRequest;

const CAPACITY: usize = 4_096;
const TTL: Duration = Duration::from_secs(600);
const ALPHA: f64 = 0.3;
/// Cold/expired candidates are neutral, not a fictitious zero-latency winner.
pub const NEUTRAL_LATENCY_MS: f64 = 1_000.0;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LatencyKey {
    subject: String,
    model: String,
    profile: String,
    adapter: String,
    endpoint: u8,
    streaming: bool,
}

impl LatencyKey {
    pub fn for_request(candidate: &RouteCandidate, req: &CanonicalRelayRequest) -> Option<Self> {
        let model = candidate
            .upstream_model
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                crate::upstream::upstream_model_helpers::resolve_model(&candidate.payload, req)
            });
        let parts = [
            candidate.runtime_subject_id(),
            model,
            candidate.protocol_profile.as_str(),
            candidate.adapter.as_str(),
        ];
        // Reject oversized identities, rather than truncating into collisions.
        if parts.iter().any(|part| part.len() > 256) {
            return None;
        }
        Some(Self {
            subject: parts[0].into(),
            model: model.into(),
            profile: parts[2].into(),
            adapter: parts[3].into(),
            endpoint: req.endpoint_kind as u8,
            streaming: req.stream,
        })
    }
}

#[derive(Clone, Copy)]
struct Sample {
    ewma_ms: f64,
    updated_at: Instant,
}

pub struct RoutingLatency {
    samples: DashMap<LatencyKey, Sample>,
    evict_lock: Mutex<()>,
    capacity: usize,
    ttl: Duration,
}

impl Default for RoutingLatency {
    fn default() -> Self {
        Self {
            samples: DashMap::new(),
            evict_lock: Mutex::new(()),
            capacity: CAPACITY,
            ttl: TTL,
        }
    }
}

impl RoutingLatency {
    pub fn record(&self, key: LatencyKey, elapsed: Duration) {
        self.record_at(key, elapsed, Instant::now());
    }

    pub fn estimate_ms(&self, key: &LatencyKey) -> Option<f64> {
        self.estimate_at(key, Instant::now())
    }

    fn record_at(&self, key: LatencyKey, elapsed: Duration, now: Instant) {
        // Finite, nonzero samples even on sub-ms clocks or enormous durations.
        let ms = elapsed.as_millis().clamp(1, 86_400_000) as f64;
        if let Some(mut existing) = self.samples.get_mut(&key) {
            existing.ewma_ms = if now.saturating_duration_since(existing.updated_at) < self.ttl {
                ALPHA * ms + (1.0 - ALPHA) * existing.ewma_ms
            } else {
                ms
            };
            existing.updated_at = now;
            return;
        }

        let _evict_guard = self.evict_lock.lock();
        if self.samples.len() >= self.capacity && !self.samples.contains_key(&key) {
            self.samples
                .retain(|_, sample| now.saturating_duration_since(sample.updated_at) < self.ttl);
            while self.samples.len() >= self.capacity {
                let oldest = self
                    .samples
                    .iter()
                    .min_by_key(|entry| entry.value().updated_at)
                    .map(|entry| entry.key().clone());
                let Some(victim) = oldest else {
                    break;
                };
                self.samples.remove(&victim);
            }
        }
        self.samples
            .entry(key)
            .and_modify(|existing| {
                existing.ewma_ms = if now.saturating_duration_since(existing.updated_at) < self.ttl
                {
                    ALPHA * ms + (1.0 - ALPHA) * existing.ewma_ms
                } else {
                    ms
                };
                existing.updated_at = now;
            })
            .or_insert(Sample {
                ewma_ms: ms,
                updated_at: now,
            });
    }

    fn estimate_at(&self, key: &LatencyKey, now: Instant) -> Option<f64> {
        if let Some(sample) = self.samples.get(key) {
            if now.saturating_duration_since(sample.updated_at) < self.ttl {
                return Some(sample.ewma_ms);
            }
        } else {
            return None;
        }
        self.samples
            .remove_if(key, |_, sample| {
                now.saturating_duration_since(sample.updated_at) >= self.ttl
            });
        self.samples.get(key).and_then(|sample| {
            (now.saturating_duration_since(sample.updated_at) < self.ttl).then_some(sample.ewma_ms)
        })
    }
}

#[cfg(test)]
mod tests;
