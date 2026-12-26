//! Use the same endpoint precedence and raw credential preparation as access routing.
use super::*;
use crate::db::model_catalog_admission::{record_astra, CatalogCredentials};
use crate::routing::config::HostedAstra;

pub(super) fn witnesses(
    projection: &CachedAccessProjection,
    visible: &[&ProjectedPlatformAccessRow],
) -> BTreeMap<String, Vec<ProjectedPlatformAccessRow>> {
    let mut ids = BTreeMap::<_, BTreeSet<_>>::new();
    for row in visible {
        ids.entry(row.model_code.as_str())
            .or_default()
            .insert(row.platform_access_id.as_str());
    }
    let mut result = BTreeMap::<_, Vec<_>>::new();
    for (model, allowed) in ids {
        for row in route_filter::route_rows_for_endpoint(projection, model, EndpointKind::Responses)
        {
            if allowed.contains(row.platform_access_id.as_str())
                && row.model_code == model
                && row.upstream_model.as_deref().is_none_or(|m| m == model)
            {
                result
                    .entry(row.provider_account_id.clone())
                    .or_default()
                    .push(row);
            }
        }
    }
    result
}

pub(super) async fn project(
    pool: &PgPool,
    projection: &CachedAccessProjection,
    visible: &[&ProjectedPlatformAccessRow],
    meta: &HashMap<String, ProviderCandidateMetaRow>,
    credentials: &CatalogCredentials,
    admit: &impl Fn(&str, Option<&str>, &str) -> bool,
    routes: &mut HostedAstra,
) -> Result<(), GatewayError> {
    let rows = witnesses(projection, visible);
    let ids: Vec<_> = rows
        .keys()
        .filter(|id| credentials.pool(id).is_some())
        .cloned()
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let accounts = sqlx::query_as::<_, crate::db::GatewayProviderPayloadRow>(
        "SELECT id,payload_inline,payload_object_key,storage_mode,status,updated_at
         FROM gateway_provider_accounts WHERE id = ANY($1) AND status = 'active'
         AND archived_at IS NULL AND (cooldown_until IS NULL OR cooldown_until <= now())",
    )
    .bind(&ids)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;
    for account in accounts {
        let (Some(witnesses), Some(provider), Some(pool)) = (
            rows.get(&account.id),
            meta.get(&account.id),
            credentials.pool(&account.id),
        ) else {
            continue;
        };
        if provider.execution_mode == "browser_backed"
            || !pool.iter().any(|cred| {
                witnesses.iter().any(|r| {
                    crate::db::model_catalog_admission::has_metadata(&cred.payload, &r.model_code)
                })
            })
        {
            continue;
        }
        let raw = match (account.payload_inline, account.payload_object_key) {
            (Some(value), _) => value.0,
            (None, Some(key)) => match async {
                crate::object_storage::gateway_object_storage()?
                    .read_json(&key)
                    .await
            }
            .await
            {
                Ok(raw) => raw,
                Err(_) => {
                    tracing::warn!("omitting Codex modes for unavailable provider metadata");
                    continue;
                }
            },
            _ => continue,
        };
        for row in witnesses {
            let model = row.model_code.as_str();
            for credential in pool {
                if crate::db::model_catalog_admission::has_metadata(&credential.payload, model)
                    && route_filter::credential_payload_supports_route_row(&credential.payload, row)
                    && admit(&account.id, Some(&credential.id), model)
                {
                    let prepared = route_context::prepare_credential(
                        provider,
                        &raw,
                        credential,
                        model,
                        row.upstream_model.as_deref(),
                    );
                    record_astra(routes, model, credential, prepared, false);
                }
            }
        }
    }
    Ok(())
}
