//! Identity-link and existing PostgreSQL row resolution for transactional route projection.

use super::identity::{normalize_base_url, pg_credential_stable_identity, static_key_fingerprint};
use super::projection_payloads::{ProjectedCredential, ProjectedProvider};
use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::object_storage::gateway_object_storage;
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, Postgres, Transaction};
use std::collections::{BTreeSet, HashMap};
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
    pub adapter: String,
    pub payload_inline: Option<Json<Value>>,
    pub payload_object_key: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub(crate) struct ExistingPgCredentialRow {
    pub id: String,
    pub provider_account_id: String,
    pub status: String,
    pub source_path: Option<String>,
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
        "SELECT id, adapter, payload_inline, payload_object_key FROM gateway_provider_accounts",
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
        SELECT id, provider_account_id, status, source_path, payload_inline, payload_object_key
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

pub(crate) fn resolve_pg_account_id(
    provider: &ProjectedProvider,
    provider_links: &HashMap<String, IdentityLinkRow>,
    existing_accounts: &HashMap<String, ExistingPgAccountRow>,
    existing_credentials: &HashMap<String, Vec<ExistingPgCredentialRow>>,
    explicit: &ExplicitIdentityMap,
) -> String {
    if let Some(id) = explicit
        .provider_id_to_pg_account_id
        .get(&provider.route_provider_id)
    {
        return id.clone();
    }
    if let Some(link) = provider_links.get(&provider.route_provider_id) {
        return link.pg_account_id.clone();
    }
    if existing_accounts.contains_key(&provider.route_provider_id) {
        return provider.route_provider_id.clone();
    }
    let provider_identities: BTreeSet<&str> = provider
        .credentials
        .iter()
        .filter_map(|c| c.stable_identity_key.as_deref())
        .collect();
    if !provider_identities.is_empty() {
        let mut matched_accounts = BTreeSet::new();
        for (account_id, creds) in existing_credentials {
            let Some(acct) = existing_accounts.get(account_id) else {
                continue;
            };
            if acct.adapter != provider.adapter {
                continue;
            }
            for row in creds {
                if let Some(payload) = row.payload_inline.as_ref().map(|j| &j.0) {
                    if let Some(ident) =
                        pg_credential_stable_identity(payload, row.source_path.as_deref())
                    {
                        if provider_identities.contains(ident.as_str()) {
                            matched_accounts.insert(account_id.clone());
                        }
                    }
                }
            }
        }
        if matched_accounts.len() == 1 {
            return matched_accounts.into_iter().next().unwrap();
        }
    }
    let target_url = normalize_base_url(&provider.base_url);
    if !target_url.is_empty() {
        let matches: Vec<&String> = existing_accounts
            .values()
            .filter(|row| row.adapter == provider.adapter)
            .filter(|row| {
                row.payload_inline
                    .as_ref()
                    .and_then(|p| p.0.get("baseUrl").or_else(|| p.0.get("base_url")))
                    .and_then(Value::as_str)
                    .map(normalize_base_url)
                    .as_deref()
                    == Some(target_url.as_str())
            })
            .map(|row| &row.id)
            .collect();
        if matches.len() == 1 {
            return matches[0].clone();
        }
    }
    provider.route_provider_id.clone()
}

pub(crate) fn resolve_pg_credential_id(
    route_provider_id: &str,
    cred: &ProjectedCredential,
    prior_link: Option<&IdentityLinkRow>,
    account_creds: &[ExistingPgCredentialRow],
    explicit: &ExplicitIdentityMap,
) -> String {
    if let Some(id) = explicit.credential_key_to_pg_credential_id.get(&(
        route_provider_id.to_string(),
        cred.route_credential_id.clone(),
    )) {
        return id.clone();
    }
    if let Some(pg_id) = prior_link.and_then(|l| l.pg_credential_id.as_deref()) {
        return pg_id.to_string();
    }
    if account_creds
        .iter()
        .any(|row| row.id == cred.route_credential_id)
    {
        return cred.route_credential_id.clone();
    }
    if let Some(target_ident) = cred.stable_identity_key.as_deref() {
        let matches: Vec<&str> = account_creds
            .iter()
            .filter(|row| {
                row.payload_inline
                    .as_ref()
                    .and_then(|p| pg_credential_stable_identity(&p.0, row.source_path.as_deref()))
                    .as_deref()
                    == Some(target_ident)
            })
            .map(|row| row.id.as_str())
            .collect();
        if matches.len() == 1 {
            return matches[0].to_string();
        }
    }
    if let Some(target_fp) = cred.static_fingerprint.as_deref() {
        let matches: Vec<&str> = account_creds
            .iter()
            .filter(|row| {
                row.payload_inline
                    .as_ref()
                    .and_then(|p| {
                        let base =
                            p.0.get("baseUrl")
                                .or_else(|| p.0.get("base_url"))
                                .and_then(Value::as_str);
                        let key =
                            p.0.get("apiKey")
                                .or_else(|| p.0.get("api_key"))
                                .and_then(Value::as_str);
                        static_key_fingerprint(base, key)
                    })
                    .as_deref()
                    == Some(target_fp)
            })
            .map(|row| row.id.as_str())
            .collect();
        if matches.len() == 1 {
            return matches[0].to_string();
        }
    }
    cred.route_credential_id.clone()
}

pub(crate) async fn read_cred_payload_opt(row: &ExistingPgCredentialRow) -> Option<Value> {
    if let Some(inline) = &row.payload_inline {
        return Some(inline.0.clone());
    }
    let key = row.payload_object_key.as_deref()?;
    gateway_object_storage().ok()?.read_json(key).await.ok()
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
