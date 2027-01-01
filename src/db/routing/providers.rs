use super::*;
use crate::routing::call_flow::{prepare_route_payload, PreparedRoutePayload};

#[cfg(test)]
mod call_flow_tests;
#[cfg(test)]
mod commandcode_tests;

pub(super) async fn fetch_active_provider_rows(
    pool: &PgPool,
) -> Result<Vec<GatewayProviderRouteRow>, GatewayError> {
    recover_expired_cooling_provider_accounts(pool).await?;
    sqlx::query_as::<_, GatewayProviderRouteRow>(
        r#"
        select
          id,
          label,
          adapter,
          protocol_family,
          protocol_profile,
          cooldown_until,
          failure_count,
          execution_mode,
          endpoint_execution_modes,
          payload_inline,
          payload_object_key
        from gateway_provider_accounts
        where status = 'active'
          and archived_at is null
          and (cooldown_until is null or cooldown_until <= now())
        order by created_at asc
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_error)
}

pub(super) async fn provider_payload_value_from_row(
    row: &GatewayProviderRouteRow,
) -> Result<Option<Value>, GatewayError> {
    let payload_value = match (&row.payload_inline, row.payload_object_key.as_deref()) {
        (Some(payload_inline), _) => payload_inline.0.clone(),
        (None, Some(object_key)) => gateway_object_storage()?.read_json(object_key).await?,
        (None, None) => return Ok(None),
    };
    Ok(Some(payload_value))
}

/// Read one original hosted credential for an already-admitted Luma task; never redispatch it.
pub(crate) async fn read_hosted_luma_payload(
    pool: &PgPool,
    provider_id: &str,
    credential_id: &str,
) -> Result<Option<ProviderAccountPayload>, GatewayError> {
    let provider = sqlx::query_as::<_, GatewayProviderRouteRow>(
        "SELECT id,label,adapter,protocol_family,protocol_profile,cooldown_until,failure_count,
                execution_mode,endpoint_execution_modes,payload_inline,payload_object_key
         FROM gateway_provider_accounts WHERE id = $1 AND status = 'active'
           AND archived_at IS NULL AND (cooldown_until IS NULL OR cooldown_until <= now())",
    )
    .bind(provider_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)?;
    let Some(provider) = provider.filter(|row| {
        canonicalize_adapter_name(&row.adapter) == crate::protocol::luma_agents::ADAPTER
    }) else {
        return Ok(None);
    };
    let credential = crate::db::get_provider_credential(pool, credential_id).await?;
    let Some(credential) = credential.filter(|row| {
        row.provider_account_id == provider_id
            && row.archived_at.is_none()
            && row.status == "active"
    }) else {
        return Ok(None);
    };
    let Some(account) = provider_payload_value_from_row(&provider).await? else {
        return Ok(None);
    };
    provider_payload_from_value(
        &provider,
        merge_provider_account_and_credential_payloads(&account, &credential.payload),
    )
}

pub(super) fn provider_payload_from_value(
    row: &GatewayProviderRouteRow,
    payload_value: impl std::borrow::Borrow<Value>,
) -> Result<Option<ProviderAccountPayload>, GatewayError> {
    let payload_value = payload_value.borrow();
    let mut payload: ProviderAccountPayload = match serde::Deserialize::deserialize(payload_value) {
        Ok(payload) => payload,
        Err(error) => {
            tracing::warn!(
                provider_account_id = %row.id,
                error = %error,
                "skip malformed provider payload while building gateway model and route catalog"
            );
            return Ok(None);
        }
    };
    // An unbound account pool is not an executable default. The catalog still
    // reads its capabilities; concrete credentials are merged and validated
    // before routing. Never borrow one account's target for another.
    if payload.base_url.is_empty()
        && matches!(
            payload_value["preset"].as_str(),
            Some(crate::protocol::cloudflare_workers_ai::PRESET | "qwen-official-api")
        )
    {
        return Ok(None);
    }
    payload.adapter = canonicalize_adapter_name(&row.adapter);
    payload.execution_mode = parse_execution_mode(&row.execution_mode).or(payload.execution_mode);
    if let Some(endpoint_execution_modes) = &row.endpoint_execution_modes {
        payload.endpoint_execution_modes = Some(
            serde_json::from_value(endpoint_execution_modes.0.clone()).map_err(|error| {
                GatewayError::server_error(format!(
                    "deserialize endpoint execution modes for {}: {error}",
                    row.id
                ))
            })?,
        );
    }
    crate::protocol::commandcode::catalog::hydrate(&mut payload, Some(payload_value))?;
    if crate::protocol::together::hydrate(&mut payload, Some(payload_value)).is_err()
        || crate::protocol::together::validate(None, &payload).is_err()
    {
        tracing::warn!(
            provider_account_id = %row.id,
            "skip invalid Together AI provider payload"
        );
        return Ok(None);
    }
    Ok(Some(crate::routing::call_flow::prepare_owned(payload)?))
}

pub(super) fn prepare_credential(
    provider: &GatewayProviderRouteRow,
    account: &Value,
    credential: &GatewayProviderCredentialView,
    model_alias: Option<&str>,
    upstream: Option<&str>,
) -> Result<Option<PreparedRoutePayload>, GatewayError> {
    let merged = merge_provider_account_and_credential_payloads(account, &credential.payload);
    let Some(payload) = provider_payload_from_value(provider, &merged)? else {
        return Ok(None);
    };
    prepare_route_payload(
        payload,
        Some(&merged),
        &provider.protocol_family,
        model_alias,
        upstream,
    )
}

pub(super) async fn build_route_candidates_for_provider(
    provider_row: &GatewayProviderRouteRow,
    credentials: Option<&Vec<super::GatewayProviderCredentialView>>,
    endpoint_kind: EndpointKind,
    model_alias: Option<String>,
    upstream_model: Option<String>,
    priority: i32,
    weight: i32,
) -> Result<Vec<RouteCandidate>, GatewayError> {
    let Some(account_payload) = provider_payload_value_from_row(provider_row).await? else {
        return Ok(Vec::new());
    };
    let mut candidates = Vec::new();
    if let Some(credentials) = credentials {
        for credential in credentials {
            if !credential_payload_supports_model(
                &credential.payload,
                model_alias.as_deref(),
                upstream_model.as_deref(),
            ) {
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
                model_alias.as_deref(),
                upstream_model.as_deref(),
            )?
            else {
                continue;
            };
            payload.credential_id = Some(credential.id.clone());
            if !payload.supports_search_endpoint(endpoint_kind) {
                continue;
            }
            candidates.push(RouteCandidate {
                provider_account_id: provider_row.id.clone(),
                provider_credential_id: Some(credential.id.clone()),
                max_concurrent_requests: crate::account_concurrency::limit_from_payload(
                    &credential.payload,
                )?,
                label: format!("{} / {}", provider_row.label, credential.label),
                payload: payload.clone(),
                protocol_family,
                protocol_profile: protocol_profile
                    .unwrap_or_else(|| provider_row.protocol_profile.clone()),
                supported_protocol_families,
                adapter,
                model_alias: model_alias.clone(),
                upstream_model: upstream_model.clone(),
                model_fallback_hop: 0,
                resolved_execution_mode: payload.resolve_execution_mode(endpoint_kind),
                priority,
                weight,
                failure_count: credential.failure_count.max(0) as u32,
                cooldown_until: credential.cooldown_until.clone(),
                routing_score: None,
                routing_health_weight: None,
                routing_capacity_weight: None,
                routing_degraded: None,
                routing_breaker_open: None,
                routing_degradation_reasons: Vec::new(),
            });
        }
        return Ok(candidates);
    }

    let Some(payload) = provider_payload_from_value(provider_row, &account_payload)? else {
        return Ok(Vec::new());
    };
    let Some(PreparedRoutePayload {
        payload,
        adapter,
        protocol_family,
        protocol_profile,
        supported_protocol_families,
    }) = prepare_route_payload(
        payload,
        Some(&account_payload),
        &provider_row.protocol_family,
        model_alias.as_deref(),
        upstream_model.as_deref(),
    )?
    else {
        return Ok(Vec::new());
    };
    if !payload.supports_search_endpoint(endpoint_kind) {
        return Ok(Vec::new());
    }
    candidates.push(RouteCandidate {
        provider_account_id: provider_row.id.clone(),
        provider_credential_id: None,
        max_concurrent_requests: crate::account_concurrency::limit_from_payload(&account_payload)?,
        label: provider_row.label.clone(),
        payload: payload.clone(),
        protocol_family,
        protocol_profile: protocol_profile.unwrap_or_else(|| provider_row.protocol_profile.clone()),
        supported_protocol_families,
        adapter,
        model_alias,
        upstream_model,
        model_fallback_hop: 0,
        resolved_execution_mode: payload.resolve_execution_mode(endpoint_kind),
        priority,
        weight,
        failure_count: provider_row.failure_count.max(0) as u32,
        cooldown_until: provider_row.cooldown_until.map(format_timestamp),
        routing_score: None,
        routing_health_weight: None,
        routing_capacity_weight: None,
        routing_degraded: None,
        routing_breaker_open: None,
        routing_degradation_reasons: Vec::new(),
    });
    Ok(candidates)
}

fn parse_execution_mode(value: &str) -> Option<ProviderExecutionMode> {
    match value.trim().to_lowercase().as_str() {
        "browser_backed" => Some(ProviderExecutionMode::BrowserBacked),
        "direct_http" => Some(ProviderExecutionMode::DirectHttp),
        _ => None,
    }
}
