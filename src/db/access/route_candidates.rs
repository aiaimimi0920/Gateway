//! Candidate construction for a single projected access row, with per-stage rejection diagnostics.

use super::route_context::prepare_credential;
use super::route_diagnostics::{
    classify_inactive_credential, record_rejection, CredentialStatusDiagnosticRow,
};
use super::route_filter::credential_payload_supports_route_row;
use super::*;
use crate::routing::call_flow::{prepare_route_payload, PreparedRoutePayload};
use crate::routing::config::RejectedCandidate;

#[allow(clippy::too_many_arguments)]
pub(super) async fn expand_row_candidates(
    pool: &PgPool,
    row: ProjectedPlatformAccessRow,
    provider_row: &ProviderCandidateMetaRow,
    credentials: Option<&Vec<GatewayProviderCredentialView>>,
    accounts_with_credentials: &BTreeSet<String>,
    cred_status_diag: &HashMap<String, Vec<CredentialStatusDiagnosticRow>>,
    sticky: Option<&GatewayAccessStickyAffinityView>,
    requested_model: &str,
    endpoint_kind: EndpointKind,
    now: OffsetDateTime,
    selected: &mut Option<ProjectedPlatformAccessRow>,
    route_candidates: &mut Vec<(bool, ProjectedPlatformAccessRow, RouteCandidate)>,
    rejected: &mut Vec<RejectedCandidate>,
) -> Result<(), GatewayError> {
    let resolved_model = row
        .upstream_model
        .clone()
        .or_else(|| Some(row.model_code.clone()));
    let sticky_matched = sticky.is_some_and(|v| v.platform_access_id == row.platform_access_id);
    let account_payload = get_provider_payload(pool, &row.provider_account_id)
        .await?
        .map(|view| view.payload);

    if let Some(credentials) = credentials {
        let Some(account_payload) = account_payload else {
            record_rejection(
                rejected,
                RejectedCandidate::from_access_filter(
                    &provider_row.id,
                    &provider_row.label,
                    None,
                    resolved_model,
                    "provider_status",
                    "provider_payload_missing",
                ),
            );
            return Ok(());
        };
        for credential in credentials {
            if crate::server_storage::identity::pg_payload_expiry(&credential.payload)
                .is_some_and(|exp| exp <= now)
            {
                record_rejection(
                    rejected,
                    RejectedCandidate::from_access_filter(
                        &provider_row.id,
                        format!("{} / {}", provider_row.label, credential.label),
                        Some(credential.id.clone()),
                        resolved_model.clone(),
                        "credential_pool",
                        "credential_token_expired",
                    ),
                );
                continue;
            }
            if !credential_payload_supports_route_row(&credential.payload, &row) {
                record_rejection(
                    rejected,
                    RejectedCandidate::from_access_filter(
                        &provider_row.id,
                        format!("{} / {}", provider_row.label, credential.label),
                        Some(credential.id.clone()),
                        resolved_model.clone(),
                        "credential_filter",
                        "model_not_supported",
                    ),
                );
                continue;
            }
            let Some(PreparedRoutePayload {
                mut payload,
                adapter,
                protocol_family,
                protocol_profile,
                supported_protocol_families,
            }) = prepare_credential(
                provider_row,
                &account_payload,
                credential,
                requested_model,
                row.upstream_model.as_deref(),
            )?
            else {
                record_rejection(
                    rejected,
                    RejectedCandidate::from_access_filter(
                        &provider_row.id,
                        format!("{} / {}", provider_row.label, credential.label),
                        Some(credential.id.clone()),
                        resolved_model.clone(),
                        "protocol_resolution",
                        "protocol_not_supported",
                    ),
                );
                continue;
            };
            if !payload.supports_search_endpoint(endpoint_kind) {
                record_rejection(
                    rejected,
                    RejectedCandidate::from_access_filter(
                        &provider_row.id,
                        format!("{} / {}", provider_row.label, credential.label),
                        Some(credential.id.clone()),
                        resolved_model.clone(),
                        "protocol_resolution",
                        "protocol_not_supported",
                    ),
                );
                continue;
            }
            if payload.default_model.is_none() {
                payload.default_model = Some(row.model_code.clone());
            }
            payload.credential_id = Some(credential.id.clone());
            let credential_sticky = sticky_matched
                && sticky.and_then(|v| v.real_credential_ref.as_deref())
                    == Some(credential.id.as_str());
            if selected.is_none() && credential_sticky {
                *selected = Some(row.clone());
            }
            route_candidates.push((
                credential_sticky,
                row.clone(),
                RouteCandidate {
                    provider_account_id: provider_row.id.clone(),
                    provider_credential_id: Some(credential.id.clone()),
                    max_concurrent_requests: crate::account_concurrency::limit_from_payload(
                        &credential.payload,
                    )?,
                    label: format!("{} / {}", provider_row.label, credential.label),
                    payload,
                    protocol_family,
                    protocol_profile: protocol_profile
                        .unwrap_or_else(|| provider_row.protocol_profile.clone()),
                    supported_protocol_families,
                    adapter,
                    model_alias: Some(requested_model.to_string()),
                    upstream_model: row.upstream_model.clone(),
                    model_fallback_hop: 0,
                    resolved_execution_mode: match provider_row.execution_mode.as_str() {
                        "browser_backed" => ProviderExecutionMode::BrowserBacked,
                        _ => ProviderExecutionMode::DirectHttp,
                    },
                    priority: 0,
                    weight: 1,
                    failure_count: credential.failure_count.max(0) as u32,
                    cooldown_until: credential.cooldown_until.clone(),
                    routing_score: None,
                    routing_health_weight: None,
                    routing_capacity_weight: None,
                    routing_degraded: Some(credential.failure_count > 0),
                    routing_breaker_open: Some(false),
                    routing_degradation_reasons: if credential.failure_count > 0 {
                        vec!["provider_credential_failures".to_string()]
                    } else {
                        Vec::new()
                    },
                },
            ));
        }
        return Ok(());
    }

    if accounts_with_credentials.contains(row.provider_account_id.as_str()) {
        if let Some(inactive_rows) = cred_status_diag.get(row.provider_account_id.as_str()) {
            for inactive in inactive_rows {
                let reason = classify_inactive_credential(inactive, now);
                record_rejection(
                    rejected,
                    RejectedCandidate::from_access_filter(
                        &provider_row.id,
                        format!("{} / {}", provider_row.label, inactive.label),
                        Some(inactive.id.clone()),
                        resolved_model.clone(),
                        "credential_pool",
                        reason,
                    ),
                );
            }
        } else {
            record_rejection(
                rejected,
                RejectedCandidate::from_access_filter(
                    &provider_row.id,
                    &provider_row.label,
                    None,
                    resolved_model,
                    "credential_pool",
                    "credential_inactive",
                ),
            );
        }
        return Ok(());
    }

    let Some(account_payload) = account_payload else {
        record_rejection(
            rejected,
            RejectedCandidate::from_access_filter(
                &provider_row.id,
                &provider_row.label,
                None,
                resolved_model,
                "provider_status",
                "provider_payload_missing",
            ),
        );
        return Ok(());
    };
    if crate::server_storage::identity::pg_payload_expiry(&account_payload)
        .is_some_and(|exp| exp <= now)
    {
        record_rejection(
            rejected,
            RejectedCandidate::from_access_filter(
                &provider_row.id,
                &provider_row.label,
                None,
                resolved_model,
                "credential_pool",
                "credential_token_expired",
            ),
        );
        return Ok(());
    }

    let mut payload = crate::routing::candidate::deserialize_provider_payload(
        &account_payload,
        Some(&provider_row.adapter),
    )
    .map_err(|error| {
        GatewayError::server_error(format!(
            "deserialize provider payload for {}: {error}",
            row.provider_account_id
        ))
    })?;
    payload.adapter = canonicalize_adapter_name(&provider_row.adapter);
    let Some(PreparedRoutePayload {
        mut payload,
        adapter,
        protocol_family,
        protocol_profile,
        supported_protocol_families,
    }) = prepare_route_payload(
        payload,
        Some(&account_payload),
        &provider_row.protocol_family,
        Some(requested_model),
        row.upstream_model.as_deref(),
    )?
    else {
        record_rejection(
            rejected,
            RejectedCandidate::from_access_filter(
                &provider_row.id,
                &provider_row.label,
                None,
                resolved_model,
                "protocol_resolution",
                "protocol_not_supported",
            ),
        );
        return Ok(());
    };
    if !payload.supports_search_endpoint(endpoint_kind) {
        record_rejection(
            rejected,
            RejectedCandidate::from_access_filter(
                &provider_row.id,
                &provider_row.label,
                None,
                resolved_model,
                "protocol_resolution",
                "protocol_not_supported",
            ),
        );
        return Ok(());
    }
    if selected.is_none() && sticky_matched {
        *selected = Some(row.clone());
    }
    if payload.default_model.is_none() {
        payload.default_model = Some(row.model_code.clone());
    }
    let upstream_model = row.upstream_model.clone();
    route_candidates.push((
        sticky_matched,
        row,
        RouteCandidate {
            provider_account_id: provider_row.id.clone(),
            provider_credential_id: None,
            max_concurrent_requests: crate::account_concurrency::limit_from_payload(
                &account_payload,
            )?,
            label: provider_row.label.clone(),
            payload,
            protocol_family,
            protocol_profile: protocol_profile
                .unwrap_or_else(|| provider_row.protocol_profile.clone()),
            supported_protocol_families,
            adapter,
            model_alias: Some(requested_model.to_string()),
            upstream_model,
            model_fallback_hop: 0,
            resolved_execution_mode: match provider_row.execution_mode.as_str() {
                "browser_backed" => ProviderExecutionMode::BrowserBacked,
                _ => ProviderExecutionMode::DirectHttp,
            },
            priority: 0,
            weight: 1,
            failure_count: provider_row.failure_count.max(0) as u32,
            cooldown_until: provider_row.cooldown_until.map(format_timestamp),
            routing_score: None,
            routing_health_weight: None,
            routing_capacity_weight: None,
            routing_degraded: Some(provider_row.failure_count > 0),
            routing_breaker_open: Some(false),
            routing_degradation_reasons: if provider_row.failure_count > 0 {
                vec!["provider_failures".to_string()]
            } else {
                Vec::new()
            },
        },
    ));
    Ok(())
}
