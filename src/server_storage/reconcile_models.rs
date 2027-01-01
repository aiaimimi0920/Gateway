//! Secret-free reconciliation report DTOs and PostgreSQL inspection loaders.

use super::identity::FreshnessDecision;
use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::object_storage::gateway_object_storage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool, Row};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconcileConflictPolicy {
    #[default]
    FailOnAmbiguous,
    PreferYamlOnStaticConflict,
    PreferPgOnStaticConflict,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileRequest {
    #[serde(default)]
    pub source_label: Option<String>,
    #[serde(default)]
    pub conflict_policy: ReconcileConflictPolicy,
    #[serde(default)]
    pub provider_overrides: HashMap<String, String>,
    #[serde(default)]
    pub credential_overrides: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDiffEntry {
    pub route_provider_id: String,
    pub label: String,
    pub adapter: String,
    pub action: String,
    pub pg_account_id: Option<String>,
    pub match_method: String,
    pub status: String,
    pub yaml_credential_count: usize,
    pub yaml_capability_count: usize,
    pub ambiguous_pg_candidates: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialDiffEntry {
    pub route_provider_id: String,
    pub route_credential_id: String,
    pub pg_account_id: Option<String>,
    pub pg_credential_id: Option<String>,
    pub match_method: String,
    pub stable_identity_key: Option<String>,
    pub freshness: FreshnessDecision,
    pub action: String,
    pub yaml_digest: String,
    pub pg_digest: Option<String>,
    pub yaml_expires_at: Option<String>,
    pub pg_expires_at: Option<String>,
    pub pg_status: Option<String>,
    pub pg_had_auth_error: bool,
    pub ambiguous_pg_candidates: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessKeyVisibilitySummary {
    pub access_key_id: String,
    pub display_name: String,
    pub bundle_count: usize,
    pub authorized_provider_ids: Vec<String>,
    pub authorized_model_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationCounts {
    pub yaml_providers: usize,
    pub yaml_credentials: usize,
    pub yaml_model_routes: usize,
    pub yaml_aliases: usize,
    pub pg_accounts_before: usize,
    pub pg_credentials_before: usize,
    pub pg_only_accounts_preserved: usize,
    pub providers_matched: usize,
    pub providers_to_create: usize,
    pub credentials_in_sync: usize,
    pub credentials_promote_yaml: usize,
    pub credentials_keep_pg: usize,
    pub credentials_to_create: usize,
    pub blocking_conflicts: usize,
    pub capabilities_projected: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationReport {
    pub dry_run: bool,
    pub namespace: String,
    pub source_label: String,
    pub conflict_policy: ReconcileConflictPolicy,
    pub can_apply: bool,
    pub already_in_sync: bool,
    pub backup_id: Option<String>,
    pub resulting_revision_id: Option<String>,
    pub bundle_permissions_expanded: bool,
    pub counts: ReconciliationCounts,
    pub providers: Vec<ProviderDiffEntry>,
    pub credentials: Vec<CredentialDiffEntry>,
    pub pg_only_account_ids: Vec<String>,
    pub access_key_visibility: Vec<AccessKeyVisibilitySummary>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackResult {
    pub backup_id: String,
    pub namespace: String,
    pub restored_revision_id: Option<String>,
    pub restored_accounts: usize,
    pub restored_credentials: usize,
    pub restored_capabilities: usize,
    pub restored_platform_access: usize,
    pub restored_aliases: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct PgAccountLoaded {
    pub id: String,
    pub adapter: String,
    pub payload: Value,
}

#[derive(Debug, Clone)]
pub(crate) struct PgCredentialLoaded {
    pub id: String,
    pub provider_account_id: String,
    pub status: String,
    pub source_path: Option<String>,
    pub last_error: Option<String>,
    pub payload: Value,
}

#[derive(Debug, FromRow)]
struct PgAccountRaw {
    id: String,
    adapter: String,
    payload_inline: Option<sqlx::types::Json<Value>>,
    payload_object_key: Option<String>,
}

#[derive(Debug, FromRow)]
struct PgCredentialRaw {
    id: String,
    provider_account_id: String,
    status: String,
    source_path: Option<String>,
    last_error: Option<String>,
    payload_inline: Option<sqlx::types::Json<Value>>,
    payload_object_key: Option<String>,
}

#[derive(Debug, FromRow)]
pub(crate) struct LinkRaw {
    pub entity_kind: String,
    pub route_provider_id: String,
    pub route_credential_id: String,
    pub pg_account_id: String,
    pub pg_credential_id: Option<String>,
}

pub(crate) async fn load_pg_accounts_hydrated(
    pool: &PgPool,
) -> Result<Vec<PgAccountLoaded>, GatewayError> {
    let rows = sqlx::query_as::<_, PgAccountRaw>(
        "SELECT id, adapter, payload_inline, payload_object_key FROM gateway_provider_accounts ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let payload = hydrate_payload(
            row.payload_inline.map(|j| j.0),
            row.payload_object_key.as_deref(),
        )
        .await;
        out.push(PgAccountLoaded {
            id: row.id,
            adapter: row.adapter,
            payload,
        });
    }
    Ok(out)
}

pub(crate) async fn load_pg_credentials_hydrated(
    pool: &PgPool,
) -> Result<Vec<PgCredentialLoaded>, GatewayError> {
    let rows = sqlx::query_as::<_, PgCredentialRaw>(
        r#"
        SELECT id, provider_account_id, status, source_path, last_error, payload_inline, payload_object_key
        FROM gateway_provider_credentials
        WHERE archived_at IS NULL
        ORDER BY created_at ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let payload = hydrate_payload(
            row.payload_inline.map(|j| j.0),
            row.payload_object_key.as_deref(),
        )
        .await;
        out.push(PgCredentialLoaded {
            id: row.id,
            provider_account_id: row.provider_account_id,
            status: row.status,
            source_path: row.source_path,
            last_error: row.last_error,
            payload,
        });
    }
    Ok(out)
}

async fn hydrate_payload(inline: Option<Value>, object_key: Option<&str>) -> Value {
    if let Some(value) = inline {
        return value;
    }
    if let Some(key) = object_key {
        if let Ok(storage) = gateway_object_storage() {
            if let Ok(value) = storage.read_json(key).await {
                return value;
            }
        }
    }
    Value::Object(serde_json::Map::new())
}

pub(crate) async fn load_links_optional(
    pool: &PgPool,
    namespace: &str,
) -> Result<Vec<LinkRaw>, GatewayError> {
    if !super::schema::authority_schema_ready(pool).await? {
        return Ok(Vec::new());
    }
    sqlx::query_as::<_, LinkRaw>(
        r#"
        SELECT entity_kind, route_provider_id, route_credential_id, pg_account_id, pg_credential_id
        FROM gateway_route_config_identity_links
        WHERE namespace = $1
        "#,
    )
    .bind(namespace)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)
}

pub(crate) async fn load_access_key_visibility(
    pool: &PgPool,
) -> Result<Vec<AccessKeyVisibilitySummary>, GatewayError> {
    let rows = sqlx::query(
        r#"
        SELECT
          ak.id,
          ak.display_name,
          COUNT(DISTINCT kb.bundle_id)::bigint AS bundle_count,
          COALESCE(ARRAY_AGG(DISTINCT pc.provider_account_id) FILTER (WHERE pc.provider_account_id IS NOT NULL), ARRAY[]::text[]) AS providers,
          COUNT(DISTINCT pac.model_code)::bigint AS model_count
        FROM gateway_access_keys ak
        LEFT JOIN gateway_access_key_bundle_bindings kb ON kb.access_key_id = ak.id
        LEFT JOIN gateway_access_bundles b ON b.id = kb.bundle_id AND b.status = 'active'
          AND (b.project_id = ak.resolved_project_id OR b.project_id IS NULL)
        LEFT JOIN gateway_access_bundle_items bi ON bi.bundle_id = b.id
        LEFT JOIN gateway_platform_access_catalog pac ON pac.id = bi.platform_access_id
          AND pac.status = 'active' AND pac.enabled_for_sale = true
        LEFT JOIN gateway_provider_capability_catalog pc ON pc.id = pac.provider_capability_id
          AND pc.enabled = true
        WHERE ak.status = 'active'
        GROUP BY ak.id, ak.display_name
        ORDER BY ak.display_name ASC, ak.id ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let mut providers: Vec<String> = row.get("providers");
            providers.sort();
            AccessKeyVisibilitySummary {
                access_key_id: row.get("id"),
                display_name: row.get("display_name"),
                bundle_count: row.get::<i64, _>("bundle_count").max(0) as usize,
                authorized_provider_ids: providers,
                authorized_model_count: row.get::<i64, _>("model_count").max(0) as usize,
            }
        })
        .collect())
}
