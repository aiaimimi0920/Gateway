//! SQL upsert and synchronization helpers for PostgreSQL serving tables.

use super::projection_matching::{ExistingPgAccountRow, ExistingPgCredentialRow};
use super::projection_payloads::{
    ProjectedAlias, ProjectedCapability, ProjectedCredential, ProjectedProvider,
};
use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::object_storage::{
    build_gateway_provider_account_object_key, build_gateway_provider_credential_object_key,
    choose_provider_payload_storage_mode, stage_provider_payload,
};
use crate::routing::candidate::ProviderExecutionMode;
use sqlx::types::Json;
use sqlx::{Postgres, Transaction};
use std::collections::{BTreeMap, HashMap};
use time::OffsetDateTime;
use uuid::Uuid;

pub(crate) async fn upsert_pg_provider_account(
    tx: &mut Transaction<'_, Postgres>,
    pg_account_id: &str,
    provider: &ProjectedProvider,
    existing: Option<&ExistingPgAccountRow>,
    now: OffsetDateTime,
) -> Result<(), GatewayError> {
    let storage_mode = choose_provider_payload_storage_mode(&provider.account_payload);
    let (payload_inline, payload_object_key) = stage_provider_payload(
        pg_account_id,
        &provider.account_payload,
        storage_mode,
        existing.and_then(|e| e.payload_object_key.as_deref()),
        build_gateway_provider_account_object_key,
    )
    .await?;
    let label: String = provider.label.trim().chars().take(120).collect();
    let sp_label: String = provider
        .service_provider_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&label)
        .chars()
        .take(120)
        .collect();
    let sp_key = sanitize_sp_key(
        provider
            .service_provider_key
            .as_deref()
            .unwrap_or(&provider.route_provider_id),
    );
    let exec_mode = match provider.execution_mode {
        ProviderExecutionMode::BrowserBacked => "browser_backed",
        ProviderExecutionMode::DirectHttp => "direct_http",
    };

    sqlx::query(
        r#"
        INSERT INTO gateway_provider_accounts (
          id, label, service_provider_key, service_provider_label, adapter, protocol_family,
          protocol_profile, status, execution_mode, endpoint_execution_modes,
          payload_inline, payload_object_key, payload_content_type, storage_mode,
          failure_count, created_at, updated_at, archived_at
        ) VALUES (
          $1, $2, $3, $4, $5, $6,
          $7, $8, $9, $10,
          $11, $12, 'application/json', $13,
          0, $14, $14, NULL
        )
        ON CONFLICT (id) DO UPDATE SET
          label = EXCLUDED.label,
          service_provider_key = EXCLUDED.service_provider_key,
          service_provider_label = EXCLUDED.service_provider_label,
          adapter = EXCLUDED.adapter,
          protocol_family = EXCLUDED.protocol_family,
          protocol_profile = EXCLUDED.protocol_profile,
          status = CASE
            WHEN EXCLUDED.status = 'disabled' THEN 'disabled'
            WHEN gateway_provider_accounts.status = 'disabled' THEN 'active'
            ELSE gateway_provider_accounts.status
          END,
          execution_mode = EXCLUDED.execution_mode,
          endpoint_execution_modes = EXCLUDED.endpoint_execution_modes,
          payload_inline = EXCLUDED.payload_inline,
          payload_object_key = EXCLUDED.payload_object_key,
          payload_content_type = 'application/json',
          storage_mode = EXCLUDED.storage_mode,
          archived_at = CASE WHEN EXCLUDED.status = 'active' THEN NULL ELSE gateway_provider_accounts.archived_at END,
          cooldown_until = CASE WHEN EXCLUDED.status = 'active' AND gateway_provider_accounts.status = 'disabled' THEN NULL ELSE gateway_provider_accounts.cooldown_until END,
          last_error = CASE WHEN EXCLUDED.status = 'active' AND gateway_provider_accounts.status = 'disabled' THEN NULL ELSE gateway_provider_accounts.last_error END,
          failure_count = CASE WHEN EXCLUDED.status = 'active' AND gateway_provider_accounts.status = 'disabled' THEN 0 ELSE gateway_provider_accounts.failure_count END,
          updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(pg_account_id)
    .bind(&label)
    .bind(&sp_key)
    .bind(&sp_label)
    .bind(&provider.adapter)
    .bind(&provider.protocol_family)
    .bind(&provider.protocol_profile)
    .bind(&provider.status)
    .bind(exec_mode)
    .bind(provider.endpoint_execution_modes.clone().map(Json))
    .bind(payload_inline.map(Json))
    .bind(payload_object_key.as_deref())
    .bind(storage_mode)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

pub(crate) async fn upsert_pg_provider_credential(
    tx: &mut Transaction<'_, Postgres>,
    pg_account_id: &str,
    pg_cred_id: &str,
    cred: &ProjectedCredential,
    existing: Option<&ExistingPgCredentialRow>,
    rotated: bool,
    now: OffsetDateTime,
) -> Result<(), GatewayError> {
    let storage_mode = choose_provider_payload_storage_mode(&cred.payload);
    let (payload_inline, payload_object_key) = stage_provider_payload(
        pg_cred_id,
        &cred.payload,
        storage_mode,
        existing.and_then(|e| e.payload_object_key.as_deref()),
        build_gateway_provider_credential_object_key,
    )
    .await?;
    let reset_health = rotated && cred.status == "active";
    let reenabled = existing.is_some_and(|e| e.status == "disabled") && cred.status == "active";

    let written = sqlx::query(
        r#"
        INSERT INTO gateway_provider_credentials (
          id, provider_account_id, label, status,
          payload_inline, payload_object_key, payload_content_type, storage_mode,
          source_kind, sync_mode, sync_state, failure_count,
          created_at, updated_at, archived_at
        ) VALUES (
          $1, $2, $3, $4,
          $5, $6, 'application/json', $7,
          'route_authority', 'manual', 'idle', 0,
          $8, $8, NULL
        )
        ON CONFLICT (id) DO UPDATE SET
          label = EXCLUDED.label,
          status = CASE
            WHEN EXCLUDED.status = 'disabled' THEN 'disabled'
            WHEN $9 OR $10 THEN 'active'
            ELSE gateway_provider_credentials.status
          END,
          payload_inline = EXCLUDED.payload_inline,
          payload_object_key = EXCLUDED.payload_object_key,
          payload_content_type = 'application/json',
          storage_mode = EXCLUDED.storage_mode,
          cooldown_until = CASE WHEN $9 OR $10 THEN NULL ELSE gateway_provider_credentials.cooldown_until END,
          last_error = CASE WHEN $9 OR $10 THEN NULL ELSE gateway_provider_credentials.last_error END,
          failure_count = CASE WHEN $9 OR $10 THEN 0 ELSE gateway_provider_credentials.failure_count END,
          archived_at = CASE WHEN EXCLUDED.status = 'active' THEN NULL ELSE gateway_provider_credentials.archived_at END,
          updated_at = EXCLUDED.updated_at
        WHERE gateway_provider_credentials.provider_account_id = EXCLUDED.provider_account_id
        "#,
    )
    .bind(pg_cred_id)
    .bind(pg_account_id)
    .bind(&cred.label)
    .bind(&cred.status)
    .bind(payload_inline.map(Json))
    .bind(payload_object_key.as_deref())
    .bind(storage_mode)
    .bind(now)
    .bind(reset_health)
    .bind(reenabled)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    if written.rows_affected() != 1 {
        return Err(GatewayError::conflict(
            "Credential belongs to another provider account",
        ));
    }
    Ok(())
}

pub(crate) async fn clear_auth_blocked_model_states(
    tx: &mut Transaction<'_, Postgres>,
    pg_account_id: &str,
    pg_cred_id: &str,
    now: OffsetDateTime,
) -> Result<(), GatewayError> {
    sqlx::query(
        r#"
        UPDATE gateway_provider_credential_model_states
        SET status = 'active', cooldown_until = NULL, failure_class = NULL,
            failure_scope = NULL, last_error = NULL, last_upstream_status = NULL,
            failure_count = 0, updated_at = $3
        WHERE provider_account_id = $1 AND provider_credential_id = $2
        "#,
    )
    .bind(pg_account_id)
    .bind(pg_cred_id)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

pub(crate) async fn sync_provider_capabilities(
    tx: &mut Transaction<'_, Postgres>,
    pg_account_id: &str,
    capabilities: &[ProjectedCapability],
    now: OffsetDateTime,
) -> Result<(usize, usize), GatewayError> {
    let mut active_cap_ids = Vec::with_capacity(capabilities.len());
    let mut pa_created = 0usize;

    for cap in capabilities {
        let cap_id: String = sqlx::query_scalar(
            r#"
            INSERT INTO gateway_provider_capability_catalog (
              id, provider_account_id, model_code, endpoint_kind, upstream_model, enabled, created_at, updated_at
            ) VALUES ($1, $2, $3, $4, $5, true, $6, $6)
            ON CONFLICT (provider_account_id, model_code, endpoint_kind) DO UPDATE SET
              upstream_model = EXCLUDED.upstream_model,
              enabled = true,
              updated_at = EXCLUDED.updated_at
            RETURNING id
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(pg_account_id)
        .bind(&cap.model_code)
        .bind(&cap.endpoint_kind)
        .bind(cap.upstream_model.as_deref())
        .bind(now)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_db_error)?;

        let existing_pa = sqlx::query(
            "SELECT id FROM gateway_platform_access_catalog WHERE provider_capability_id = $1 LIMIT 1",
        )
        .bind(&cap_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_db_error)?;

        if existing_pa.is_some() {
            sqlx::query(
                r#"
                UPDATE gateway_platform_access_catalog
                SET upstream_model = $2, updated_at = $3
                WHERE provider_capability_id = $1
                "#,
            )
            .bind(&cap_id)
            .bind(cap.upstream_model.as_deref())
            .bind(now)
            .execute(&mut **tx)
            .await
            .map_err(map_db_error)?;
        } else {
            sqlx::query(
                r#"
                INSERT INTO gateway_platform_access_catalog (
                  id, provider_capability_id, model_code, endpoint_kind, upstream_model,
                  platform_tier, status, operator_weight, routing_priority, enabled_for_sale,
                  notes, created_at, updated_at
                ) VALUES ($1, $2, $3, $4, $5, 'high', 'active', 1, 100, true, NULL, $6, $6)
                "#,
            )
            .bind(Uuid::new_v4().to_string())
            .bind(&cap_id)
            .bind(&cap.model_code)
            .bind(&cap.endpoint_kind)
            .bind(cap.upstream_model.as_deref())
            .bind(now)
            .execute(&mut **tx)
            .await
            .map_err(map_db_error)?;
            pa_created += 1;
        }
        active_cap_ids.push(cap_id);
    }

    if active_cap_ids.is_empty() {
        sqlx::query(
            "UPDATE gateway_provider_capability_catalog SET enabled = false, updated_at = $2 WHERE provider_account_id = $1 AND enabled = true",
        )
        .bind(pg_account_id)
        .bind(now)
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    } else {
        sqlx::query(
            "UPDATE gateway_provider_capability_catalog SET enabled = false, updated_at = $3 WHERE provider_account_id = $1 AND enabled = true AND NOT (id = ANY($2))",
        )
        .bind(pg_account_id)
        .bind(&active_cap_ids)
        .bind(now)
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    }

    Ok((capabilities.len(), pa_created))
}

pub(crate) async fn sync_model_aliases(
    tx: &mut Transaction<'_, Postgres>,
    namespace: &str,
    aliases: &[ProjectedAlias],
    resolved_provider_pg_ids: &HashMap<String, String>,
    now: OffsetDateTime,
) -> Result<usize, GatewayError> {
    let mut synced = 0usize;
    let mut desired: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    for entry in aliases {
        if let Some(pg_id) = resolved_provider_pg_ids.get(&entry.route_provider_id) {
            desired.insert(
                (entry.alias.clone(), pg_id.clone()),
                entry.upstream_model.clone(),
            );
        }
    }
    // Retire only global mappings still matching the previous route document.
    // Project-specific aliases and independently edited PostgreSQL targets survive.
    let (names, accounts): (Vec<_>, Vec<_>) = desired
        .keys()
        .map(|(alias, account)| (alias.as_str(), account.as_str()))
        .unzip();
    sqlx::query(r#"
        UPDATE gateway_model_aliases a SET enabled = false, updated_at = $4
        FROM gateway_route_config_state s
        JOIN gateway_route_config_revisions r ON r.namespace = s.namespace AND r.revision_id = s.parent_revision_id
        JOIN gateway_route_config_identity_links l ON l.namespace = s.namespace AND l.entity_kind = 'provider'
        WHERE s.namespace = $1 AND l.pg_account_id = a.provider_account_id
          AND a.project_id IS NULL AND a.scope_type = 'global' AND a.enabled
          AND r.document_json->'aliases'->>a.alias = a.upstream_model
          AND r.document_json->'providers' @> jsonb_build_array(jsonb_build_object('id', l.route_provider_id))
          AND NOT EXISTS (SELECT 1 FROM unnest($2::text[], $3::text[]) d(name, account)
                          WHERE d.name = a.alias AND d.account = a.provider_account_id)
    "#).bind(namespace).bind(names).bind(accounts).bind(now)
        .execute(&mut **tx).await.map_err(map_db_error)?;
    for ((alias, pg_account_id), upstream_model) in &desired {
        let existing_id: Option<String> = sqlx::query_scalar(
            r#"
            SELECT id FROM gateway_model_aliases
            WHERE project_id IS NULL AND alias = $1 AND provider_account_id = $2
            LIMIT 1
            "#,
        )
        .bind(alias)
        .bind(pg_account_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_db_error)?;
        if let Some(id) = existing_id {
            sqlx::query(
                "UPDATE gateway_model_aliases SET upstream_model = $2, enabled = true, updated_at = $3 WHERE id = $1",
            )
            .bind(id)
            .bind(upstream_model.as_deref())
            .bind(now)
            .execute(&mut **tx)
            .await
            .map_err(map_db_error)?;
        } else {
            sqlx::query(
                r#"
                INSERT INTO gateway_model_aliases (
                  id, project_id, scope_type, alias, provider_account_id, upstream_model,
                  priority, weight, enabled, created_at, updated_at
                ) VALUES ($1, NULL, 'global', $2, $3, $4, 100, 1, true, $5, $5)
                "#,
            )
            .bind(Uuid::new_v4().to_string())
            .bind(alias)
            .bind(pg_account_id)
            .bind(upstream_model.as_deref())
            .bind(now)
            .execute(&mut **tx)
            .await
            .map_err(map_db_error)?;
        }
        synced += 1;
    }
    Ok(synced)
}

fn sanitize_sp_key(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_sep = false;
        } else if matches!(ch, ' ' | '-' | '_' | '/' | '.' | ':') && !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "custom_provider".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}
