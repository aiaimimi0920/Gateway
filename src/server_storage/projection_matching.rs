//! Identity-link and existing PostgreSQL row resolution for transactional route projection.

use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::object_storage::gateway_object_storage;
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, Postgres, Transaction};
use std::collections::HashMap;
use time::OffsetDateTime;

#[derive(Debug, Clone, FromRow)]
pub(crate) struct IdentityLinkRow {
    pub entity_kind: String,
    pub route_provider_id: String,
    pub route_credential_id: String,
    pub pg_account_id: String,
    pub pg_credential_id: Option<String>,
    pub credential_version: i64,
    pub auth_material_digest: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub(crate) struct ExistingPgAccountRow {
    pub id: String,
    pub payload_object_key: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub(crate) struct ExistingPgCredentialRow {
    pub id: String,
    pub provider_account_id: String,
    pub status: String,
    pub payload_inline: Option<Json<Value>>,
    pub payload_object_key: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct ExplicitIdentityMap {
    pub provider_id_to_pg_account_id: HashMap<String, String>,
    pub credential_key_to_pg_credential_id: HashMap<(String, String), String>,
}

pub(crate) async fn load_identity_links(
    tx: &mut Transaction<'_, Postgres>,
    namespace: &str,
) -> Result<Vec<IdentityLinkRow>, GatewayError> {
    sqlx::query_as::<_, IdentityLinkRow>(
        r#"
        SELECT entity_kind, route_provider_id, route_credential_id, pg_account_id,
               pg_credential_id, credential_version, auth_material_digest
        FROM gateway_route_config_identity_links
        WHERE namespace = $1
        "#,
    )
    .bind(namespace)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_error)
}

pub(crate) async fn load_existing_pg_accounts(
    tx: &mut Transaction<'_, Postgres>,
) -> Result<HashMap<String, ExistingPgAccountRow>, GatewayError> {
    let rows = sqlx::query_as::<_, ExistingPgAccountRow>(
        "SELECT id, payload_object_key FROM gateway_provider_accounts",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_error)?;
    Ok(rows.into_iter().map(|r| (r.id.clone(), r)).collect())
}

pub(crate) async fn load_existing_pg_credentials(
    tx: &mut Transaction<'_, Postgres>,
) -> Result<HashMap<String, Vec<ExistingPgCredentialRow>>, GatewayError> {
    let rows = sqlx::query_as::<_, ExistingPgCredentialRow>(
        r#"
        SELECT id, provider_account_id, status, payload_inline, payload_object_key
        FROM gateway_provider_credentials
        "#,
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_error)?;
    let mut map: HashMap<String, Vec<ExistingPgCredentialRow>> = HashMap::new();
    for row in rows {
        map.entry(row.provider_account_id.clone())
            .or_default()
            .push(row);
    }
    Ok(map)
}

pub(crate) async fn read_cred_payload_opt(
    row: &ExistingPgCredentialRow,
) -> Result<Option<Value>, GatewayError> {
    if let Some(inline) = &row.payload_inline {
        return Ok(Some(inline.0.clone()));
    }
    match row.payload_object_key.as_deref() {
        Some(key) => gateway_object_storage()?.read_json(key).await.map(Some),
        None => Ok(None),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn upsert_identity_link(
    tx: &mut Transaction<'_, Postgres>,
    namespace: &str,
    entity_kind: &str,
    route_provider_id: &str,
    route_credential_id: &str,
    stable_identity_key: Option<&str>,
    pg_account_id: &str,
    pg_credential_id: Option<&str>,
    credential_version: i64,
    auth_material_digest: Option<&str>,
    token_expires_at: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<(), GatewayError> {
    sqlx::query(
        r#"
        INSERT INTO gateway_route_config_identity_links (
          namespace, entity_kind, route_provider_id, route_credential_id,
          stable_identity_key, pg_account_id, pg_credential_id,
          credential_version, auth_material_digest, token_expires_at, updated_at
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        ON CONFLICT (namespace, entity_kind, route_provider_id, route_credential_id) DO UPDATE SET
          stable_identity_key = COALESCE(EXCLUDED.stable_identity_key, gateway_route_config_identity_links.stable_identity_key),
          pg_account_id = EXCLUDED.pg_account_id,
          pg_credential_id = EXCLUDED.pg_credential_id,
          credential_version = EXCLUDED.credential_version,
          auth_material_digest = EXCLUDED.auth_material_digest,
          token_expires_at = EXCLUDED.token_expires_at,
          updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(namespace)
    .bind(entity_kind)
    .bind(route_provider_id)
    .bind(route_credential_id)
    .bind(stable_identity_key)
    .bind(pg_account_id)
    .bind(pg_credential_id)
    .bind(credential_version)
    .bind(auth_material_digest)
    .bind(token_expires_at)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    Ok(())
}
