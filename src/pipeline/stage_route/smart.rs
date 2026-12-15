//! Apply advisory dimensions only after eligibility filtering; keep projected rows aligned.
use super::*;
use crate::auth::session::AuthenticatedSession;
use crate::routing::smart::{tier, Dimension, Order};
use sha2::{Digest, Sha256};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[path = "prefix_affinity.rs"]
mod prefix_affinity;

const PG_ROUTING_ORDER_TTL: Duration = Duration::from_secs(60);
const PG_ROUTING_ORDER_CAPACITY: usize = 4_096;
const COOLING_SWEEP_INTERVAL_MS: u64 = 5_000;

type RoutingOrderCacheKey = (String, String, String);

static PG_ROUTING_ORDER_CACHE: LazyLock<
    dashmap::DashMap<RoutingOrderCacheKey, (Instant, Option<Order>)>,
> = LazyLock::new(Default::default);

pub(super) fn trigger_cooling_sweep(state: &Arc<AppState>) {
    static LAST_SWEEP_MS: AtomicU64 = AtomicU64::new(0);
    if state.shutdown.is_requested() {
        return;
    }
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64;
    let previous = LAST_SWEEP_MS.load(Ordering::Relaxed);
    if now_ms.saturating_sub(previous) < COOLING_SWEEP_INTERVAL_MS {
        return;
    }
    if LAST_SWEEP_MS
        .compare_exchange(previous, now_ms, Ordering::AcqRel, Ordering::Relaxed)
        .is_ok()
    {
        let state = Arc::clone(state);
        tokio::spawn(async move {
            crate::provider_runtime::sweep_cooling_provider_accounts_best_effort(&state, 10).await;
        });
    }
}

fn hash_optional_field(hasher: &mut Sha256, value: Option<&str>) {
    match value {
        None => hasher.update([0u8]),
        Some(text) => {
            hasher.update([1u8]);
            hasher.update((text.len() as u64).to_le_bytes());
            hasher.update(text.as_bytes());
        }
    }
}

fn compute_session_scope_hex(identity: &AuthenticatedSession, session: &str) -> String {
    let mut hasher = Sha256::new();
    hash_optional_field(&mut hasher, Some(&identity.tenant_id));
    hash_optional_field(&mut hasher, Some(&identity.project_id));
    hash_optional_field(&mut hasher, identity.access_key_id.as_deref());
    hash_optional_field(&mut hasher, identity.api_key_id.as_deref());
    hash_optional_field(&mut hasher, identity.user_credential_id.as_deref());
    hash_optional_field(&mut hasher, Some(session));
    hex::encode(hasher.finalize())
}

pub(crate) fn session_scope(ctx: &PipelineContext) -> Option<String> {
    // These labels were bounded and disambiguated at the HTTP trust boundary.
    // A request ID is not a conversation; never use x-client-request-id here.
    let identity = ctx.session.as_ref()?;
    let implicit_fallback;
    let session = if let Some(explicit) = [
        "session-id",
        "session_id",
        "x-http-session-id",
        "x-session-id",
        "x-session-affinity",
    ]
    .iter()
    .find_map(|name| ctx.client_session_hints.get(*name).map(String::as_str))
    .or(ctx.canonical_req.explicit_session_key.as_deref())
    .map(str::trim)
    .filter(|value| !value.is_empty())
    {
        explicit
    } else {
        implicit_fallback = prefix_affinity::implicit_session_token(&ctx.canonical_req)?;
        implicit_fallback.as_str()
    };
    let mut tag_hasher = std::collections::hash_map::DefaultHasher::new();
    (
        identity.tenant_id.as_str(),
        identity.project_id.as_str(),
        identity.access_key_id.as_deref(),
        identity.api_key_id.as_deref(),
        identity.user_credential_id.as_deref(),
        session,
    )
        .hash(&mut tag_hasher);
    let input_tag = tag_hasher.finish();
    let (cached_tag, cached_scope) = ctx
        .session_scope_cache
        .get_or_init(|| (input_tag, compute_session_scope_hex(identity, session)));
    if *cached_tag == input_tag {
        Some(cached_scope.clone())
    } else {
        Some(compute_session_scope_hex(identity, session))
    }
}

pub(crate) fn preferred_account(
    ctx: &PipelineContext,
    state: &AppState,
) -> Option<(String, String)> {
    state.lifecycle.smart_routing.sticky_account(
        session_scope(ctx).as_deref(),
        ctx.canonical_req
            .requested_model
            .as_deref()
            .unwrap_or_default(),
    )
}

async fn cached_pg_routing_order(
    pool: &sqlx::PgPool,
    id: &str,
    tenant_id: &str,
    project_id: &str,
) -> Result<Option<Order>, GatewayError> {
    let cache_key = (id.to_owned(), tenant_id.to_owned(), project_id.to_owned());
    if let Some(entry) = PG_ROUTING_ORDER_CACHE.get(&cache_key) {
        if entry.0.elapsed() < PG_ROUTING_ORDER_TTL {
            return Ok(entry.1.clone());
        }
    }
    let value: Option<Option<serde_json::Value>> = sqlx::query_scalar(
        "SELECT metadata->'routingOrder' FROM gateway_access_keys WHERE id=$1 AND resolved_tenant_id=$2 AND resolved_project_id=$3 AND status='active'",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| GatewayError::server_error("Cannot read access key routing policy"))?;
    let parsed = value
        .flatten()
        .filter(|v| !v.is_null())
        .map(serde_json::from_value::<Order>)
        .transpose()
        .map_err(|_| GatewayError::bad_request("Invalid access key routingOrder"))?;
    let now = Instant::now();
    if PG_ROUTING_ORDER_CACHE.len() >= PG_ROUTING_ORDER_CAPACITY {
        PG_ROUTING_ORDER_CACHE.retain(|_, (cached_at, _)| {
            now.saturating_duration_since(*cached_at) < PG_ROUTING_ORDER_TTL
        });
        if PG_ROUTING_ORDER_CACHE.len() >= PG_ROUTING_ORDER_CAPACITY {
            if let Some(oldest) = PG_ROUTING_ORDER_CACHE
                .iter()
                .min_by_key(|entry| entry.value().0)
                .map(|entry| entry.key().clone())
            {
                PG_ROUTING_ORDER_CACHE.remove(&oldest);
            }
        }
    }
    PG_ROUTING_ORDER_CACHE.insert(cache_key, (now, parsed.clone()));
    Ok(parsed)
}

pub(super) async fn apply(
    ctx: &mut PipelineContext,
    state: &Arc<AppState>,
) -> Result<(), GatewayError> {
    let runtime = &state.lifecycle.smart_routing;
    let policy = runtime.policy().map_err(GatewayError::bad_request)?;
    let key_order = if let (Some(local), Some(id)) = (
        &state.local_runtime,
        crate::local_runtime::access_keys::local_key_id(state, ctx.session.as_ref()),
    ) {
        local.routing_order(id).await?
    } else if let (Some(pool), Some(session)) = (&state.pg_pool, &ctx.session) {
        if let Some(id) = session.access_key_id.as_deref() {
            cached_pg_routing_order(pool, id, &session.tenant_id, &session.project_id).await?
        } else {
            None
        }
    } else {
        None
    };
    let order = if let Some(header) = ctx.request_headers.get("x-gateway-routing-order") {
        serde_json::from_value::<Order>(serde_json::json!(header
            .split(',')
            .map(str::trim)
            .collect::<Vec<_>>()))
        .map_err(|_| GatewayError::bad_request("Invalid routing order"))?
    } else {
        key_order.unwrap_or_else(|| policy.order.clone())
    };
    let strategy_label = format!(
        "sticky_then_{}",
        order
            .0
            .iter()
            .map(|d| match d {
                Dimension::Availability => "availability",
                Dimension::Intelligence => "intelligence",
                Dimension::Price => "price",
            })
            .collect::<Vec<_>>()
            .join("_")
    );
    if ctx.candidates.len() <= 1 {
        if !ctx.projected_access_candidates.is_empty()
            && ctx.projected_access_candidates.len() != ctx.candidates.len()
        {
            return Err(GatewayError::server_error(
                "Projected routing rows are misaligned",
            ));
        }
        ctx.route_selection_strategy = Some(strategy_label);
        return Ok(());
    }
    let model = ctx
        .canonical_req
        .requested_model
        .as_deref()
        .unwrap_or_default();
    let scope = session_scope(ctx);
    let sticky = runtime.sticky(scope.as_deref(), model);
    let account = runtime.sticky_account(scope.as_deref(), model);
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let snapshot = ctx
        .cash_route_snapshot
        .clone()
        .unwrap_or_else(|| state.route_config.snapshot());
    let mut pool_orders = std::collections::HashMap::new();
    let mut pricing_cache: std::collections::HashMap<String, Option<serde_json::Value>> =
        std::collections::HashMap::new();
    let mut cooldown_cache: std::collections::HashMap<String, bool> =
        std::collections::HashMap::new();
    let mut scored = Vec::with_capacity(ctx.candidates.len());
    for (index, candidate) in ctx.candidates.iter().enumerate() {
        let cand_model = candidate
            .upstream_model
            .as_deref()
            .filter(|value| !value.is_empty())
            .unwrap_or(model);
        let measured = policy
            .measurements
            .iter()
            .find(|row| row.provider == candidate.provider_account_id && row.model == model);
        let intelligence = measured
            .filter(|row| row.valid_until_unix.is_none_or(|expiry| expiry > now))
            .and_then(|row| row.intelligence)
            .unwrap_or(100.0);
        let mut price = f64::INFINITY;
        if let Some(row) = measured {
            if let (Some(input), Some(output)) = (row.input_per_million, row.output_per_million) {
                price = input + output;
            }
        }
        if !price.is_finite() {
            let cached_payload = match pricing_cache.entry(candidate.provider_account_id.clone()) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => entry.insert(
                    crate::cash_billing::pricing::payload(state, &candidate.provider_account_id)
                        .await
                        .ok(),
                ),
            };
            if let Some(payload) = cached_payload {
                if let Ok(quote) = crate::cash_billing::pricing::quote(
                    &snapshot,
                    candidate,
                    cand_model,
                    None,
                    ctx.account_group_id.as_deref(),
                    payload,
                ) {
                    // Equal input/output workload; all candidates use the same units and weights.
                    price = (quote.prompt_micros_per_1k_tokens as f64
                        + quote.completion_micros_per_1k_tokens as f64)
                        * quote.group_multiplier_ppm as f64
                        / 1_000_000.0
                        * quote.account_multiplier_ppm as f64
                        / 1_000_000.0
                        / 1000.0;
                }
            }
        }
        let blocked = candidate.routing_score.is_some_and(|score| score <= 0.0)
            || candidate.cooldown_until.as_deref().is_some_and(|expiry| {
                if let Some(&in_cooldown) = cooldown_cache.get(expiry) {
                    return in_cooldown;
                }
                let in_cooldown = time::OffsetDateTime::parse(
                    expiry,
                    &time::format_description::well_known::Rfc3339,
                )
                .is_ok_and(|parsed| parsed.unix_timestamp() > now);
                cooldown_cache.insert(expiry.to_owned(), in_cooldown);
                in_cooldown
            });
        let rank = pool_orders
            .entry(candidate.model_fallback_hop)
            .or_insert_with(|| snapshot.pool_order(model, candidate.model_fallback_hop))
            .and_then(|order| order.get(&candidate.provider_account_id))
            .copied()
            .unwrap_or(usize::MAX);
        scored.push((
            index,
            blocked,
            if candidate.model_fallback_hop == 0
                && account.as_ref().is_some_and(|(provider, credential)| {
                    provider == &candidate.provider_account_id
                        && Some(credential.as_str())
                            == candidate
                                .provider_credential_id
                                .as_deref()
                                .or(candidate.payload.credential_id.as_deref())
                })
            {
                2u8
            } else if candidate.model_fallback_hop == 0 {
                u8::from(sticky.as_deref() == Some(&candidate.provider_account_id))
            } else {
                0u8
            },
            tier(runtime.score(&candidate.provider_account_id, model)),
            tier(intelligence),
            price,
            candidate.model_fallback_hop,
            rank,
        ));
    }
    scored.sort_by(|a, b| {
        let hop_cmp = a.6.cmp(&b.6);
        if !hop_cmp.is_eq() {
            return hop_cmp;
        }
        let eligible = a.1.cmp(&b.1);
        if !eligible.is_eq() {
            return eligible;
        }
        if a.7 != b.7 {
            return a.7.cmp(&b.7);
        }
        if !a.1 && a.2 != b.2 {
            return b.2.cmp(&a.2);
        }
        for dimension in &order.0 {
            let result = match dimension {
                Dimension::Availability => b.3.cmp(&a.3),
                Dimension::Intelligence => b.4.cmp(&a.4),
                Dimension::Price => a.5.total_cmp(&b.5),
            };
            if !result.is_eq() {
                return result;
            }
        }
        a.0.cmp(&b.0)
    });
    let mut candidates: Vec<Option<_>> = std::mem::take(&mut ctx.candidates)
        .into_iter()
        .map(Some)
        .collect();
    let projected_raw = std::mem::take(&mut ctx.projected_access_candidates);
    if !projected_raw.is_empty() && projected_raw.len() != candidates.len() {
        return Err(GatewayError::server_error(
            "Projected routing rows are misaligned",
        ));
    }
    ctx.candidates = scored
        .iter()
        .filter_map(|s| candidates[s.0].take())
        .collect();
    if !projected_raw.is_empty() {
        let mut projected: Vec<Option<_>> = projected_raw.into_iter().map(Some).collect();
        ctx.projected_access_candidates = scored
            .iter()
            .filter_map(|s| projected[s.0].take())
            .collect();
    }
    ctx.route_selection_strategy = Some(strategy_label);
    Ok(())
}
