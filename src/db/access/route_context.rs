use super::projection::get_or_rebuild_access_projection_with_status;
use super::projection_queries::{
    load_provider_accounts_with_any_credentials, load_provider_candidate_meta_map,
    load_provider_credential_map_for_rows,
};
use super::route_candidates::expand_row_candidates;
use super::route_diagnostics::{
    diagnose_empty_projection_rows, load_credential_status_diagnostics,
    load_provider_status_diagnostics, record_rejection,
};
use super::route_filter::route_rows_for_endpoint;
use super::*;
use crate::routing::call_flow::{prepare_route_payload, PreparedRoutePayload};
use crate::routing::config::RejectedCandidate;

pub(super) fn prepare_credential(
    provider: &ProviderCandidateMetaRow,
    account: &Value,
    credential: &GatewayProviderCredentialView,
    requested_model: &str,
    upstream: Option<&str>,
) -> Result<Option<PreparedRoutePayload>, GatewayError> {
    let merged = merge_provider_account_and_credential_payloads(account, &credential.payload);
    let mut payload =
        crate::routing::candidate::deserialize_provider_payload(&merged, Some(&provider.adapter))
            .map_err(|error| {
            GatewayError::server_error(format!(
                "deserialize provider credential payload for {}: {error}",
                credential.id
            ))
        })?;
    payload.adapter = canonicalize_adapter_name(&provider.adapter);
    prepare_route_payload(
        payload,
        Some(&merged),
        &provider.protocol_family,
        Some(requested_model),
        upstream,
    )
}

pub async fn resolve_access_key_route_context(
    pool: &PgPool,
    redis_pool: &RedisPool,
    access_key_id: &str,
    requested_model: &str,
    endpoint_kind: EndpointKind,
    estimated_tokens: u64,
    explicit_session_key: Option<&str>,
) -> Result<ResolvedAccessKeyRouteContext, GatewayError> {
    resolve_access_key_route_context_with_reservation(
        pool,
        redis_pool,
        access_key_id,
        requested_model,
        endpoint_kind,
        estimated_tokens,
        explicit_session_key,
        None,
    )
    .await
}

pub(crate) async fn resolve_access_key_route_context_with_reservation(
    pool: &PgPool,
    redis_pool: &RedisPool,
    access_key_id: &str,
    requested_model: &str,
    endpoint_kind: EndpointKind,
    estimated_tokens: u64,
    explicit_session_key: Option<&str>,
    reserved_access_key_id: Option<&str>,
) -> Result<ResolvedAccessKeyRouteContext, GatewayError> {
    let access_key = find_access_key_auth_by_id(pool, access_key_id)
        .await?
        .ok_or_else(|| GatewayError::not_found("access key 不存在"))?;
    validate_access_key_auth(&access_key)?;
    let (projection, cache_hit) =
        get_or_rebuild_access_projection_with_status(pool, redis_pool, &access_key).await?;
    let sticky = inspect_access_sticky_affinity(
        redis_pool,
        access_key_id,
        requested_model,
        explicit_session_key,
    )
    .await?;
    let total_for_model = projection
        .rows_by_model
        .get(requested_model)
        .map_or(0, Vec::len);
    let rows = route_rows_for_endpoint(&projection, requested_model, endpoint_kind);
    let total_for_endpoint = rows.len();

    let mut diagnostics = AccessRouteDiagnostics {
        projection_version: projection.projection_version.clone(),
        projection_cache_hit: cache_hit,
        total_projected_rows_for_model: total_for_model,
        total_projected_rows_for_endpoint: total_for_endpoint,
        key_has_active_bundles: !projection.rows_by_model.is_empty(),
        other_endpoint_authorized: false,
        unsynced_catalog_providers: Vec::new(),
        rejected_candidates: Vec::new(),
    };

    if rows.is_empty() {
        let (has_bundles, other_ep, unsynced) =
            diagnose_empty_projection_rows(pool, &access_key, &projection, requested_model).await?;
        diagnostics.key_has_active_bundles = has_bundles;
        diagnostics.other_endpoint_authorized = other_ep;
        diagnostics.unsynced_catalog_providers = unsynced;
        return Ok(ResolvedAccessKeyRouteContext {
            hosted_astra: Default::default(),
            requesting_access_key_id: access_key.id.clone(),
            key_kind: access_key.key_kind.clone(),
            model: requested_model.to_string(),
            sticky,
            selected: None,
            candidates: Vec::new(),
            route_candidates: Vec::new(),
            diagnostics,
        });
    }

    let provider_account_ids = rows
        .iter()
        .map(|row| row.provider_account_id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let provider_meta = load_provider_candidate_meta_map(pool, &provider_account_ids).await?;
    let missing_ids = provider_account_ids
        .iter()
        .filter(|id| !provider_meta.contains_key(*id))
        .cloned()
        .collect::<Vec<_>>();
    let provider_status_diag = load_provider_status_diagnostics(pool, &missing_ids).await?;
    let credential_map = load_provider_credential_map_for_rows(pool, &provider_account_ids).await?;
    let accounts_with_credentials =
        load_provider_accounts_with_any_credentials(pool, &provider_account_ids).await?;
    let inactive_cred_providers: Vec<String> = provider_account_ids
        .iter()
        .filter(|id| {
            accounts_with_credentials.contains(id.as_str())
                && !credential_map.contains_key(id.as_str())
        })
        .cloned()
        .collect();
    let cred_status_diag =
        load_credential_status_diagnostics(pool, &inactive_cred_providers).await?;

    let now = now_utc();
    let mut selected = None;
    let mut route_candidates = Vec::new();
    for row in rows {
        let diag_label = provider_status_diag
            .get(&row.provider_account_id)
            .map(|p| p.label.as_str())
            .or_else(|| {
                provider_meta
                    .get(&row.provider_account_id)
                    .map(|p| p.label.as_str())
            })
            .unwrap_or(&row.provider_account_id);
        let resolved_model = row
            .upstream_model
            .clone()
            .or_else(|| Some(row.model_code.clone()));

        if reserved_access_key_id != Some(row.source_access_key_id.as_str()) {
            let balance = evaluate_access_key_balance(
                pool,
                redis_pool,
                &row.source_access_key_id,
                estimated_tokens,
            )
            .await?;
            if !balance.allowed {
                record_rejection(
                    &mut diagnostics.rejected_candidates,
                    RejectedCandidate::from_access_filter(
                        &row.provider_account_id,
                        diag_label,
                        None,
                        resolved_model,
                        "access_balance",
                        "access_balance_exhausted",
                    ),
                );
                continue;
            }
        }

        let Some(provider_row) = provider_meta.get(&row.provider_account_id) else {
            let reason = match provider_status_diag.get(&row.provider_account_id) {
                None => "provider_not_found",
                Some(p) if p.archived_at.is_some() || p.status == "disabled" => "account_disabled",
                Some(p)
                    if p.status == "cooling"
                        || p.cooldown_until.is_some_and(|until| until > now) =>
                {
                    "provider_cooling"
                }
                Some(_) => "account_disabled",
            };
            record_rejection(
                &mut diagnostics.rejected_candidates,
                RejectedCandidate::from_access_filter(
                    &row.provider_account_id,
                    diag_label,
                    None,
                    resolved_model,
                    "provider_status",
                    reason,
                ),
            );
            continue;
        };
        if provider_row.cooldown_until.is_some_and(|value| value > now) {
            record_rejection(
                &mut diagnostics.rejected_candidates,
                RejectedCandidate::from_access_filter(
                    &provider_row.id,
                    &provider_row.label,
                    None,
                    resolved_model,
                    "provider_status",
                    "provider_cooling",
                ),
            );
            continue;
        }
        let creds = credential_map.get(row.provider_account_id.as_str());
        expand_row_candidates(
            pool,
            row,
            provider_row,
            creds,
            &accounts_with_credentials,
            &cred_status_diag,
            sticky.as_ref(),
            requested_model,
            endpoint_kind,
            now,
            &mut selected,
            &mut route_candidates,
            &mut diagnostics.rejected_candidates,
        )
        .await?;
    }

    route_candidates.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then(right.1.routing_priority.cmp(&left.1.routing_priority))
            .then(right.1.operator_weight.cmp(&left.1.operator_weight))
            .then(
                platform_tier_rank(&right.1.platform_tier)
                    .cmp(&platform_tier_rank(&left.1.platform_tier)),
            )
            .then(left.1.provider_account_id.cmp(&right.1.provider_account_id))
    });
    if selected.is_none() {
        selected = route_candidates.first().map(|entry| entry.1.clone());
    }

    Ok(ResolvedAccessKeyRouteContext {
        hosted_astra: crate::db::model_catalog_admission::astra_routes(
            Some(requested_model),
            route_candidates.iter().map(|entry| &entry.2),
            &credential_map,
        ),
        requesting_access_key_id: access_key.id.clone(),
        key_kind: access_key.key_kind.clone(),
        model: requested_model.to_string(),
        sticky,
        selected,
        candidates: route_candidates
            .iter()
            .map(|entry| entry.1.clone())
            .collect(),
        route_candidates: route_candidates.into_iter().map(|entry| entry.2).collect(),
        diagnostics,
    })
}
