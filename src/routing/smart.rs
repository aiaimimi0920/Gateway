//! Session-local stickiness and bounded model-specific availability, independent of authorization.
use dashmap::DashMap;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Borrow,
    hash::{Hash, Hasher},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    Availability,
    Intelligence,
    Price,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(try_from = "Vec<Dimension>")]
pub struct Order(pub Vec<Dimension>);
impl TryFrom<Vec<Dimension>> for Order {
    type Error = &'static str;
    fn try_from(value: Vec<Dimension>) -> Result<Self, Self::Error> {
        if value.len() != 3
            || [
                Dimension::Availability,
                Dimension::Intelligence,
                Dimension::Price,
            ]
            .iter()
            .any(|dimension| value.iter().filter(|v| *v == dimension).count() != 1)
        {
            return Err(
                "routing order must contain availability, intelligence and price exactly once",
            );
        }
        Ok(Self(value))
    }
}
impl Default for Order {
    fn default() -> Self {
        Self(vec![
            Dimension::Availability,
            Dimension::Intelligence,
            Dimension::Price,
        ])
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub order: Order,
    pub measurements: Vec<Measurement>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    pub provider: String,
    pub model: String,
    pub intelligence: Option<f64>,
    pub valid_until_unix: Option<i64>,
    pub input_per_million: Option<f64>,
    pub output_per_million: Option<f64>,
}
impl Policy {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.measurements.len() > 4096 {
            return Err("too many model measurements");
        }
        for row in &self.measurements {
            if row.provider.len() > 256
                || row.model.len() > 256
                || row.provider.is_empty()
                || row.model.is_empty()
                || row
                    .intelligence
                    .is_some_and(|v| !v.is_finite() || !(0.0..=100.0).contains(&v))
                || [row.input_per_million, row.output_per_million]
                    .into_iter()
                    .flatten()
                    .any(|v| !v.is_finite() || v < 0.0)
            {
                return Err("invalid model measurement");
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AvailabilityKey {
    provider: String,
    model: String,
}

trait AvailabilityLookup {
    fn pair(&self) -> (&str, &str);
}

impl AvailabilityLookup for AvailabilityKey {
    fn pair(&self) -> (&str, &str) {
        (&self.provider, &self.model)
    }
}

impl AvailabilityLookup for (&str, &str) {
    fn pair(&self) -> (&str, &str) {
        *self
    }
}

impl Hash for AvailabilityKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.pair().hash(state);
    }
}

impl<'a> Borrow<dyn AvailabilityLookup + 'a> for AvailabilityKey {
    fn borrow(&self) -> &(dyn AvailabilityLookup + 'a) {
        self
    }
}

impl PartialEq for dyn AvailabilityLookup + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.pair() == other.pair()
    }
}

impl Eq for dyn AvailabilityLookup + '_ {}

impl Hash for dyn AvailabilityLookup + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.pair().hash(state);
    }
}

#[derive(Debug, Default)]
pub struct SmartRouting {
    policy: std::sync::OnceLock<Result<Policy, String>>,
    availability: DashMap<AvailabilityKey, (f64, Instant)>,
    sticky: DashMap<String, Sticky>,
    evict_lock: Mutex<()>,
}
#[derive(Debug)]
struct Sticky {
    model: String,
    provider: String,
    credential: Option<String>,
    at: Instant,
    request: uuid::Uuid,
}
const LIMIT: usize = 4096;
const STICKY_TTL: Duration = Duration::from_secs(3600);

impl SmartRouting {
    pub(crate) fn reset_provider(&self, provider: &str) {
        self.availability
            .retain(|key, _| key.provider.as_str() != provider);
        self.sticky
            .retain(|_, entry| entry.provider.as_str() != provider);
    }
    pub fn policy(&self) -> Result<&Policy, String> {
        self.policy
            .get_or_init(|| {
                let settings = gateway_local_data::startup::StartupConfig::load()
                    .map_err(|e| e.to_string())?;
                let policy: Policy = settings
                    .routing_policy
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|e| e.to_string())?
                    .unwrap_or_default();
                policy.validate().map_err(str::to_owned)?;
                Ok(policy)
            })
            .as_ref()
            .map_err(Clone::clone)
    }
    pub fn begin(&self, scope: Option<&str>, model: &str, provider: &str) {
        self.begin_request(scope, model, provider, uuid::Uuid::nil());
    }
    pub fn begin_request(
        &self,
        scope: Option<&str>,
        model: &str,
        provider: &str,
        request: uuid::Uuid,
    ) {
        self.begin_account_request(scope, model, provider, None, request);
    }
    /// Capture the admitted concrete account before sending, without retaining its secrets.
    pub fn begin_account_request(
        &self,
        scope: Option<&str>,
        model: &str,
        provider: &str,
        credential: Option<&str>,
        request: uuid::Uuid,
    ) {
        let Some(scope) = scope else { return };
        let now = Instant::now();
        if let Some(mut existing) = self.sticky.get_mut(scope) {
            existing.model = model.to_owned();
            existing.provider = provider.to_owned();
            existing.credential = credential.map(str::to_owned);
            existing.at = now;
            existing.request = request;
            return;
        }
        if self.sticky.len() >= LIMIT {
            let _guard = self.evict_lock.lock();
            if self.sticky.len() >= LIMIT && !self.sticky.contains_key(scope) {
                self.sticky
                    .retain(|_, v| now.saturating_duration_since(v.at) < STICKY_TTL);
                while self.sticky.len() >= LIMIT {
                    let oldest = self
                        .sticky
                        .iter()
                        .min_by_key(|entry| entry.value().at)
                        .map(|entry| entry.key().clone());
                    let Some(key) = oldest else { break };
                    self.sticky.remove(&key);
                }
            }
        }
        self.sticky.insert(
            scope.to_owned(),
            Sticky {
                model: model.to_owned(),
                provider: provider.to_owned(),
                credential: credential.map(str::to_owned),
                at: now,
                request,
            },
        );
    }
    pub fn sticky(&self, scope: Option<&str>, model: &str) -> Option<String> {
        let entry = self.sticky.get(scope?)?;
        (entry.model == model && entry.at.elapsed() < STICKY_TTL).then(|| entry.provider.clone())
    }
    /// Provider and account are read atomically from the same session/model record.
    pub fn sticky_account(&self, scope: Option<&str>, model: &str) -> Option<(String, String)> {
        let entry = self.sticky.get(scope?)?;
        if entry.model != model || entry.at.elapsed() >= STICKY_TTL {
            return None;
        }
        Some((entry.provider.clone(), entry.credential.clone()?))
    }
    pub fn score(&self, provider: &str, model: &str) -> f64 {
        let lookup = (provider, model);
        let query: &dyn AvailabilityLookup = &lookup;
        self.availability
            .get(query)
            .map(|entry| {
                let (value, at) = *entry.value();
                recovered(value, at.elapsed())
            })
            .unwrap_or(100.0)
    }
    /// Only terminal upstream failure releases stickiness, never an intermediate retry.
    /// A late completion must not evict a newer request, even to the same provider.
    pub fn release_failed_request(
        &self,
        scope: Option<&str>,
        model: &str,
        provider: &str,
        request: uuid::Uuid,
    ) {
        let Some(scope) = scope else { return };
        self.sticky.remove_if(scope, |_, entry| {
            entry.model == model && entry.provider == provider && entry.request == request
        });
    }
    pub fn outcome(&self, provider: &str, model: &str, success: bool) {
        let delta = if success { 5.0 } else { -15.0 };
        let now = Instant::now();
        let lookup = (provider, model);
        let query: &dyn AvailabilityLookup = &lookup;
        if let Some(mut existing) = self.availability.get_mut(query) {
            let (prev_score, prev_at) = *existing.value();
            let next_score =
                (recovered(prev_score, now.saturating_duration_since(prev_at)) + delta)
                    .clamp(0.0, 100.0);
            *existing.value_mut() = (next_score, now);
            return;
        }
        let key = AvailabilityKey {
            provider: provider.to_owned(),
            model: model.to_owned(),
        };
        if self.availability.len() >= LIMIT {
            let _guard = self.evict_lock.lock();
            while self.availability.len() >= LIMIT && !self.availability.contains_key(&key) {
                let oldest = self
                    .availability
                    .iter()
                    .min_by_key(|entry| entry.value().1)
                    .map(|entry| entry.key().clone());
                let Some(old) = oldest else { break };
                self.availability.remove(&old);
            }
        }
        self.availability
            .entry(key)
            .and_modify(|existing| {
                let next_score = (recovered(existing.0, now.saturating_duration_since(existing.1))
                    + delta)
                    .clamp(0.0, 100.0);
                *existing = (next_score, now);
            })
            .or_insert_with(|| ((100.0 + delta).clamp(0.0, 100.0), now));
    }
}
fn recovered(score: f64, elapsed: Duration) -> f64 {
    // One point per minute, lazy evaluation: no per-candidate timer/task.
    (score + elapsed.as_secs_f64() / 60.0).min(100.0)
}
pub fn tier(score: f64) -> u8 {
    (score.clamp(0.0, 100.0) / 25.0).floor().min(3.0) as u8
}
