//! Transactional projection of authoritative RouteConfig documents into PostgreSQL serving tables.
//!
//! Preserves existing PostgreSQL provider/credential UUIDs, bundle bindings, balances, and audit
//! history via `gateway_route_config_identity_links`. Never auto-expands bundle permissions.

use super::identity::{pg_auth_material_digest, short_digest};
pub use super::projection_matching::ExplicitIdentityMap;
use super::projection_matching::{
    load_existing_pg_accounts, load_existing_pg_credentials, load_identity_links,
    read_cred_payload_opt, upsert_identity_link, IdentityLinkRow,
};
use super::projection_payloads::compile_projection;
use super::projection_sql::{
    clear_auth_blocked_model_states, sync_model_aliases, sync_provider_capabilities,
    upsert_pg_provider_account, upsert_pg_provider_credential,
};
use crate::db::access::bump_all_access_projection_versions;
use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::routing::config::RouteConfigYaml;
use sqlx::{Postgres, Row, Transaction};
use std::collections::{BTreeSet, HashMap};
use time::OffsetDateTime;

#[derive(Debug, Default, Clone)]
pub struct ProjectionOutcome {
    pub touched_account_ids: Vec<String>,
    pub touched_credential_ids: Vec<String>,
    pub rotated_credential_ids: Vec<String>,
    pub disabled_account_ids: Vec<String>,
    pub disabled_credential_ids: Vec<String>,
    pub capability_upsert_count: usize,
    pub platform_access_created_count: usize,
    pub alias_synced_count: usize,
}

pub async fn project_document_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    namespace: &str,
    document: &RouteConfigYaml,
    explicit: &ExplicitIdentityMap,
    now: OffsetDateTime,
) -> Result<ProjectionOutcome, GatewayError> {
    let compiled = compile_projection(document)?;
    let links = load_identity_links(tx, namespace).await?;
    let existing_accounts = load_existing_pg_accounts(tx).await?;
    let existing_credentials = load_existing_pg_credentials(tx).await?;

    let mut provider_links: HashMap<String, IdentityLinkRow> = HashMap::new();
    let mut cred_links: HashMap<(String, String), IdentityLinkRow> = HashMap::new();
    for link in links {
        if link.entity_kind == "provider" {
            provider_links.insert(link.route_provider_id.clone(), link);
        } else {
            cred_links.insert(
                (
                    link.route_provider_id.clone(),
                    link.route_credential_id.clone(),
                ),
                link,
            );
        }
    }

    let mut outcome = ProjectionOutcome::default();
    let mut resolved_provider_pg_ids: HashMap<String, String> = HashMap::new();
    let mut seen_route_providers = BTreeSet::new();
    // A shared adapter, origin or secret is not an identity. Only reconciliation
    // may adopt an existing unlinked row, after validating its match plan.
    let mut owners: HashMap<_, _> = provider_links
        .values()
        .map(|l| (l.pg_account_id.clone(), l.route_provider_id.clone()))
        .collect();
    let mut occupied_creds: BTreeSet<_> = existing_credentials
        .values()
        .flatten()
        .map(|c| c.id.clone())
        .collect();

    for provider in &compiled.providers {
        seen_route_providers.insert(provider.route_provider_id.clone());
        let route_id = &provider.route_provider_id;
        let mapped = explicit
            .provider_id_to_pg_account_id
            .get(route_id)
            .or_else(|| provider_links.get(route_id).map(|l| &l.pg_account_id));
        let pg_account_id = mapped.unwrap_or(route_id).clone();
        if (mapped.is_none() && existing_accounts.contains_key(&pg_account_id))
            || owners
                .insert(pg_account_id.clone(), route_id.clone())
                .is_some_and(|old| old != *route_id)
        {
            return Err(GatewayError::conflict(
                "Provider identity is already in use; reconcile storage before saving",
            ));
        }
        let existing_account = existing_accounts.get(&pg_account_id);
        upsert_pg_provider_account(tx, &pg_account_id, provider, existing_account, now).await?;
        upsert_identity_link(
            tx,
            namespace,
            "provider",
            &provider.route_provider_id,
            "",
            None,
            &pg_account_id,
            None,
            1,
            None,
            None,
            now,
        )
        .await?;
        outcome.touched_account_ids.push(pg_account_id.clone());
        resolved_provider_pg_ids.insert(provider.route_provider_id.clone(), pg_account_id.clone());

        let account_creds = existing_credentials
            .get(&pg_account_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut seen_route_creds = BTreeSet::new();
        let mut any_cred_rotated = false;

        for cred in &provider.credentials {
            seen_route_creds.insert(cred.route_credential_id.clone());
            let key = (route_id.clone(), cred.route_credential_id.clone());
            let prior_link = cred_links.get(&key);
            let pg_cred_id = explicit
                .credential_key_to_pg_credential_id
                .get(&key)
                .or_else(|| prior_link.and_then(|l| l.pg_credential_id.as_ref()))
                .cloned()
                .unwrap_or_else(|| {
                    // YAML IDs are provider-scoped; PostgreSQL IDs are global.
                    if occupied_creds.insert(cred.route_credential_id.clone()) {
                        cred.route_credential_id.clone()
                    } else {
                        uuid::Uuid::new_v4().to_string()
                    }
                });
            let existing_cred = account_creds.iter().find(|row| row.id == pg_cred_id);
            let prev_digest = match existing_cred {
                Some(row) => read_cred_payload_opt(row)
                    .await?
                    .map(|v| pg_auth_material_digest(&v)),
                None => prior_link.and_then(|l| l.auth_material_digest.clone()),
            };
            let rotated = prev_digest
                .as_deref()
                .is_some_and(|old| old != cred.auth_material_digest);
            let next_version = prior_link
                .map(|l| {
                    if rotated {
                        l.credential_version + 1
                    } else {
                        l.credential_version
                    }
                })
                .unwrap_or(1);

            upsert_pg_provider_credential(
                tx,
                &pg_account_id,
                &pg_cred_id,
                cred,
                existing_cred,
                rotated,
                now,
            )
            .await?;

            if (rotated || existing_cred.is_some_and(|row| row.status == "disabled"))
                && cred.status == "active"
            {
                any_cred_rotated = true;
                if rotated {
                    outcome.rotated_credential_ids.push(pg_cred_id.clone());
                }
                clear_auth_blocked_model_states(tx, &pg_account_id, &pg_cred_id, now).await?;
                tracing::info!(
                    provider_account_id = %pg_account_id,
                    provider_credential_id = %pg_cred_id,
                    digest = %short_digest(&cred.auth_material_digest),
                    "Updated PostgreSQL credential and reset stale auth/cooldown state"
                );
            }

            upsert_identity_link(
                tx,
                namespace,
                "credential",
                &provider.route_provider_id,
                &cred.route_credential_id,
                cred.stable_identity_key.as_deref(),
                &pg_account_id,
                Some(&pg_cred_id),
                next_version,
                Some(&cred.auth_material_digest),
                cred.token_expires_at,
                now,
            )
            .await?;
            outcome.touched_credential_ids.push(pg_cred_id);
        }

        if any_cred_rotated && provider.status == "active" {
            sqlx::query(
                r#"
                UPDATE gateway_provider_accounts
                SET status = 'active', cooldown_until = NULL, last_error = NULL, failure_count = 0, updated_at = $2
                WHERE id = $1 AND status = 'cooling'
                "#,
            )
            .bind(&pg_account_id)
            .bind(now)
            .execute(&mut **tx)
            .await
            .map_err(map_db_error)?;
        }

        for ((route_pid, route_cid), link) in &cred_links {
            if route_pid == &provider.route_provider_id && !seen_route_creds.contains(route_cid) {
                if let Some(pg_cred_id) = link.pg_credential_id.as_deref() {
                    sqlx::query(
                        r#"
                        UPDATE gateway_provider_credentials
                        SET status = 'disabled', archived_at = COALESCE(archived_at, $2), updated_at = $2
                        WHERE id = $1
                        "#,
                    )
                    .bind(pg_cred_id)
                    .bind(now)
                    .execute(&mut **tx)
                    .await
                    .map_err(map_db_error)?;
                    outcome.disabled_credential_ids.push(pg_cred_id.to_string());
                }
            }
        }

        let (cap_count, pa_created) =
            sync_provider_capabilities(tx, &pg_account_id, &provider.capabilities, now).await?;
        outcome.capability_upsert_count += cap_count;
        outcome.platform_access_created_count += pa_created;
    }

    for (route_pid, link) in &provider_links {
        if !seen_route_providers.contains(route_pid) {
            disable_removed_provider(tx, &link.pg_account_id, now).await?;
            outcome
                .disabled_account_ids
                .push(link.pg_account_id.clone());
        }
    }

    outcome.alias_synced_count = sync_model_aliases(
        tx,
        namespace,
        &compiled.aliases,
        &resolved_provider_pg_ids,
        now,
    )
    .await?;

    bump_all_access_projection_versions(tx, now).await?;
    Ok(outcome)
}

async fn disable_removed_provider(
    tx: &mut Transaction<'_, Postgres>,
    pg_account_id: &str,
    now: OffsetDateTime,
) -> Result<(), GatewayError> {
    sqlx::query(
        r#"
        UPDATE gateway_provider_accounts
        SET status = 'disabled', archived_at = COALESCE(archived_at, $2), updated_at = $2
        WHERE id = $1
        "#,
    )
    .bind(pg_account_id)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    sqlx::query(
        r#"
        UPDATE gateway_provider_credentials
        SET status = 'disabled', archived_at = COALESCE(archived_at, $2), updated_at = $2
        WHERE provider_account_id = $1
        "#,
    )
    .bind(pg_account_id)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    sqlx::query(
        r#"
        UPDATE gateway_provider_capability_catalog
        SET enabled = false, updated_at = $2
        WHERE provider_account_id = $1
        "#,
    )
    .bind(pg_account_id)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

/// Reject stale background OAuth refreshes whose token expiry predates PostgreSQL's current token.
pub async fn guard_refresh_freshness_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    namespace: &str,
    document: &RouteConfigYaml,
) -> Result<(), GatewayError> {
    let links = sqlx::query(
        r#"
        SELECT route_provider_id, route_credential_id, token_expires_at, auth_material_digest
        FROM gateway_route_config_identity_links
        WHERE namespace = $1 AND entity_kind = 'credential'
        "#,
    )
    .bind(namespace)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_error)?;

    let mut link_map: HashMap<(String, String), (Option<OffsetDateTime>, Option<String>)> =
        HashMap::new();
    for row in links {
        link_map.insert(
            (
                row.get::<String, _>("route_provider_id"),
                row.get::<String, _>("route_credential_id"),
            ),
            (
                row.get::<Option<OffsetDateTime>, _>("token_expires_at"),
                row.get::<Option<String>, _>("auth_material_digest"),
            ),
        );
    }

    for provider in &document.providers {
        for (idx, cred) in provider.credentials.iter().enumerate() {
            let cid = crate::routing::config::effective_credential_id(&provider.id, idx, cred)
                .into_owned();
            let Some((Some(existing_exp), Some(existing_digest))) =
                link_map.get(&(provider.id.clone(), cid.clone()))
            else {
                continue;
            };
            let candidate_digest = super::identity::yaml_auth_material_digest(cred);
            if candidate_digest == *existing_digest {
                continue;
            }
            if let Some(candidate_exp) = super::identity::extract_effective_expiry(
                cred.expires_at.as_deref(),
                cred.api_key.as_deref(),
            ) {
                if candidate_exp < *existing_exp {
                    return Err(GatewayError::conflict(format!(
                        "Rejected stale OAuth refresh for '{}/{}': candidate expiry is older than authoritative PostgreSQL credential",
                        provider.id, cid
                    ))
                    .with_code("stale_credential_refresh_rejected"));
                }
            }
        }
    }
    Ok(())
}
