//! Schema readiness and divergence inspection for Server-mode PostgreSQL route authority.

use crate::console::redis_store::RouteConfigRedisRevision;
use crate::console::revision::RevisionMetadata;
use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::routing::config::RouteConfigYaml;
use serde::Serialize;
use sqlx::{FromRow, PgPool, Row};
use time::OffsetDateTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerAuthorityState {
    /// `013-gateway-server-route-authority.sql` has not been applied yet.
    MigrationRequired,
    /// PostgreSQL holds an active route authority revision and is the single source of truth.
    Active,
    /// Both `gateway_route_config_state` and `gateway_provider_accounts` are empty; ready for bootstrap.
    NeedsBootstrap,
    /// `gateway_route_config_state` is empty while `gateway_provider_accounts` already has rows.
    /// Explicit dry-run/apply reconciliation is required so existing PG accounts/bundles are preserved.
    ReconciliationRequired,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationBackupSummary {
    pub id: String,
    pub namespace: String,
    pub source_label: String,
    pub status: String,
    pub created_at: String,
    pub applied_at: Option<String>,
    pub rolled_back_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStorageStatus {
    pub storage_mode: &'static str,
    pub namespace: String,
    pub authority_state: ServerAuthorityState,
    pub schema_ready: bool,
    pub active_revision_id: Option<String>,
    pub active_sequence: Option<i64>,
    pub active_updated_at: Option<String>,
    pub pg_provider_account_count: i64,
    pub pg_provider_credential_count: i64,
    pub pg_capability_count: i64,
    pub pg_platform_access_count: i64,
    pub pg_bundle_count: i64,
    pub pg_access_key_count: i64,
    pub identity_link_count: i64,
    pub in_memory_provider_count: usize,
    pub in_memory_revision_id: String,
    pub recent_backups: Vec<MigrationBackupSummary>,
}

#[derive(Debug, FromRow)]
struct RouteStateRow {
    active_revision_id: String,
    sequence: i64,
    document_json: sqlx::types::Json<serde_json::Value>,
    metadata_json: sqlx::types::Json<serde_json::Value>,
    updated_at: OffsetDateTime,
}

pub async fn authority_schema_ready(pool: &PgPool) -> Result<bool, GatewayError> {
    let present: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.gateway_route_config_state')::text")
            .fetch_optional(pool)
            .await
            .map_err(map_db_error)?
            .flatten();
    Ok(present.is_some())
}

pub async fn load_pg_active_revision(
    pool: &PgPool,
    namespace: &str,
) -> Result<Option<RouteConfigRedisRevision>, GatewayError> {
    if !authority_schema_ready(pool).await? {
        return Ok(None);
    }
    let row = sqlx::query_as::<_, RouteStateRow>(
        r#"
        SELECT active_revision_id, sequence, document_json, metadata_json, updated_at
        FROM gateway_route_config_state
        WHERE namespace = $1
        LIMIT 1
        "#,
    )
    .bind(namespace)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let metadata: RevisionMetadata =
        serde_json::from_value(row.metadata_json.0).map_err(|error| {
            GatewayError::server_error(format!(
                "corrupt gateway_route_config_state metadata for '{}': {error}",
                row.active_revision_id
            ))
        })?;
    let document: RouteConfigYaml =
        serde_json::from_value(row.document_json.0).map_err(|error| {
            GatewayError::server_error(format!(
                "corrupt gateway_route_config_state document for '{}': {error}",
                row.active_revision_id
            ))
        })?;
    let _ = (row.sequence, row.updated_at);
    RouteConfigRedisRevision::new(metadata, document)
        .map_err(|error| {
            GatewayError::server_error(format!(
                "invalid gateway_route_config_state revision '{}': {error}",
                row.active_revision_id
            ))
        })
        .map(Some)
}

pub async fn load_pg_active_revision_id(
    pool: &PgPool,
    namespace: &str,
) -> Result<Option<String>, GatewayError> {
    if !authority_schema_ready(pool).await? {
        return Ok(None);
    }
    sqlx::query_scalar::<_, String>(
        "SELECT active_revision_id FROM gateway_route_config_state WHERE namespace = $1 LIMIT 1",
    )
    .bind(namespace)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)
}

pub async fn count_pg_provider_accounts(pool: &PgPool) -> Result<i64, GatewayError> {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM gateway_provider_accounts")
        .fetch_one(pool)
        .await
        .map_err(map_db_error)
}

pub async fn inspect_server_storage_status(
    pool: &PgPool,
    namespace: &str,
    in_memory_provider_count: usize,
    in_memory_revision_id: String,
) -> Result<ServerStorageStatus, GatewayError> {
    let schema_ready = authority_schema_ready(pool).await?;
    let counts = sqlx::query(
        r#"
        SELECT
          (SELECT count(*) FROM gateway_provider_accounts) AS accounts,
          (SELECT count(*) FROM gateway_provider_credentials WHERE archived_at IS NULL) AS credentials,
          (SELECT count(*) FROM gateway_provider_capability_catalog) AS capabilities,
          (SELECT count(*) FROM gateway_platform_access_catalog) AS platform_access,
          (SELECT count(*) FROM gateway_access_bundles) AS bundles,
          (SELECT count(*) FROM gateway_access_keys) AS access_keys
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(map_db_error)?;
    let pg_provider_account_count: i64 = counts.get("accounts");
    let pg_provider_credential_count: i64 = counts.get("credentials");
    let pg_capability_count: i64 = counts.get("capabilities");
    let pg_platform_access_count: i64 = counts.get("platform_access");
    let pg_bundle_count: i64 = counts.get("bundles");
    let pg_access_key_count: i64 = counts.get("access_keys");

    if !schema_ready {
        return Ok(ServerStorageStatus {
            storage_mode: "server",
            namespace: namespace.to_string(),
            authority_state: ServerAuthorityState::MigrationRequired,
            schema_ready: false,
            active_revision_id: None,
            active_sequence: None,
            active_updated_at: None,
            pg_provider_account_count,
            pg_provider_credential_count,
            pg_capability_count,
            pg_platform_access_count,
            pg_bundle_count,
            pg_access_key_count,
            identity_link_count: 0,
            in_memory_provider_count,
            in_memory_revision_id,
            recent_backups: Vec::new(),
        });
    }

    let state_row = sqlx::query(
        r#"
        SELECT active_revision_id, sequence, updated_at
        FROM gateway_route_config_state
        WHERE namespace = $1
        LIMIT 1
        "#,
    )
    .bind(namespace)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)?;

    let identity_link_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM gateway_route_config_identity_links WHERE namespace = $1",
    )
    .bind(namespace)
    .fetch_one(pool)
    .await
    .map_err(map_db_error)?;

    let backup_rows = sqlx::query(
        r#"
        SELECT id, namespace, source_label, status, created_at, applied_at, rolled_back_at
        FROM gateway_route_config_migration_backups
        WHERE namespace = $1
        ORDER BY created_at DESC
        LIMIT 20
        "#,
    )
    .bind(namespace)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;

    let recent_backups = backup_rows
        .into_iter()
        .map(|row| MigrationBackupSummary {
            id: row.get("id"),
            namespace: row.get("namespace"),
            source_label: row.get("source_label"),
            status: row.get("status"),
            created_at: crate::db::format_timestamp(row.get("created_at")),
            applied_at: row
                .get::<Option<OffsetDateTime>, _>("applied_at")
                .map(crate::db::format_timestamp),
            rolled_back_at: row
                .get::<Option<OffsetDateTime>, _>("rolled_back_at")
                .map(crate::db::format_timestamp),
        })
        .collect();

    let (authority_state, active_revision_id, active_sequence, active_updated_at) =
        if let Some(row) = state_row {
            (
                ServerAuthorityState::Active,
                Some(row.get::<String, _>("active_revision_id")),
                Some(row.get::<i64, _>("sequence")),
                Some(crate::db::format_timestamp(
                    row.get::<OffsetDateTime, _>("updated_at"),
                )),
            )
        } else if pg_provider_account_count > 0 {
            (
                ServerAuthorityState::ReconciliationRequired,
                None,
                None,
                None,
            )
        } else {
            (ServerAuthorityState::NeedsBootstrap, None, None, None)
        };

    Ok(ServerStorageStatus {
        storage_mode: "server",
        namespace: namespace.to_string(),
        authority_state,
        schema_ready: true,
        active_revision_id,
        active_sequence,
        active_updated_at,
        pg_provider_account_count,
        pg_provider_credential_count,
        pg_capability_count,
        pg_platform_access_count,
        pg_bundle_count,
        pg_access_key_count,
        identity_link_count,
        in_memory_provider_count,
        in_memory_revision_id,
        recent_backups,
    })
}
