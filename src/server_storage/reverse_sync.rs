//! Synchronizes direct PostgreSQL provider/credential writes back into the unified route authority
//! and invalidates access projections so no split-brain can emerge from either write direction.

use super::identity::{extract_effective_expiry, payload_secret_str, pg_auth_material_digest};
use crate::console::document::validate_route_document;
use crate::console::redis_store::{RouteConfigRedisRevision, RouteConfigRedisStore};
use crate::console::revision::{RevisionActor, RevisionMetadata};
use crate::db::access::{bump_all_access_projection_versions, clear_access_projection_cache};
use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::routing::config::{effective_credential_id, RouteConfigYaml};
use deadpool_redis::Pool as RedisPool;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

/// Destructive legacy operations cannot be represented by the refresh writer.
/// Refuse them before touching folder-sync files or deleting serving rows.
pub(crate) async fn require_unlinked(
    pool: &PgPool,
    kind: &str,
    id: &str,
) -> Result<(), GatewayError> {
    if super::schema::authority_schema_ready(pool).await? && sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM gateway_route_config_identity_links WHERE entity_kind = $1 AND CASE WHEN $1 = 'provider' THEN pg_account_id ELSE pg_credential_id END = $2)"
    ).bind(kind).bind(id).fetch_one(pool).await.map_err(map_db_error)? {
        return Err(GatewayError::conflict("This identity is managed by route configuration; edit it in the route editor")
            .with_code("route_authority_managed_identity"));
    }
    Ok(())
}

/// Bump access projection versions in PostgreSQL and clear Redis projection caches.
/// Called after direct PG provider-account or provider-credential mutations.
pub async fn invalidate_access_projections(
    pg_pool: &PgPool,
    redis_pool: &RedisPool,
) -> Result<(), GatewayError> {
    let mut tx = pg_pool.begin().await.map_err(map_db_error)?;
    bump_all_access_projection_versions(&mut tx, OffsetDateTime::now_utc()).await?;
    tx.commit().await.map_err(map_db_error)?;
    clear_access_projection_cache(redis_pool).await?;
    Ok(())
}

/// Authority writes lock state before credentials. Resolve the owning namespace
/// from the PG identity, not from a hard-coded keepalive default.
pub(crate) async fn lock_credential_authority(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    account: &str,
) -> Result<Option<String>, GatewayError> {
    let links = sqlx::query("SELECT l.namespace, l.pg_account_id FROM gateway_route_config_identity_links l JOIN gateway_route_config_state s ON s.namespace = l.namespace WHERE l.entity_kind = 'credential' AND l.pg_credential_id = $1 ORDER BY l.namespace LIMIT 2 FOR UPDATE OF s")
        .bind(id).fetch_all(&mut **tx).await.map_err(map_db_error)?;
    match links.as_slice() {
        [] => Ok(None),
        [row] if row.get::<String, _>("pg_account_id") == account => Ok(Some(row.get("namespace"))),
        _ => Err(GatewayError::conflict(
            "Credential authority is ambiguous or belongs to another account",
        )),
    }
}

pub(crate) async fn sync_credential_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    namespace: &str,
    pg_credential_id: &str,
    updated_payload: &Value,
    updated_status: &str,
    message: &str,
) -> Result<RouteConfigRedisRevision, GatewayError> {
    let link = sqlx::query(
        r#"
        SELECT route_provider_id, route_credential_id, credential_version
        FROM gateway_route_config_identity_links
        WHERE namespace = $1 AND entity_kind = 'credential' AND pg_credential_id = $2
        LIMIT 1
        "#,
    )
    .bind(namespace)
    .bind(pg_credential_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_db_error)?;

    let Some(link) = link else {
        return Err(GatewayError::conflict("Credential identity link changed"));
    };
    let route_provider_id: String = link.get("route_provider_id");
    let route_credential_id: String = link.get("route_credential_id");
    let prev_version: i64 = link.get("credential_version");

    let state_row = sqlx::query(
        r#"
        SELECT active_revision_id, sequence, document_json
        FROM gateway_route_config_state
        WHERE namespace = $1
        FOR UPDATE
        "#,
    )
    .bind(namespace)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_db_error)?;

    let Some(state_row) = state_row else {
        return Err(GatewayError::conflict("Route authority changed"));
    };
    let parent_rev: String = state_row.get("active_revision_id");
    let sequence: i64 = state_row.get("sequence");
    let doc_json: sqlx::types::Json<Value> = state_row.get("document_json");
    let mut document: RouteConfigYaml = serde_json::from_value(doc_json.0).map_err(|error| {
        GatewayError::server_error(format!("parse route authority document: {error}"))
    })?;

    super::reconcile_match::adopt_pg_credential_into_document(
        &mut document,
        &route_provider_id,
        &route_credential_id,
        updated_payload,
    );
    let mut changed = false;
    if let Some(provider) = document
        .providers
        .iter_mut()
        .find(|p| p.id == route_provider_id)
    {
        for (idx, cred) in provider.credentials.iter_mut().enumerate() {
            if effective_credential_id(&provider.id, idx, cred) == route_credential_id {
                if matches!(updated_status, "active" | "disabled" | "archived") {
                    cred.enabled = Some(updated_status == "active");
                }
                changed = true;
                break;
            }
        }
    }

    if !changed {
        return Err(GatewayError::conflict(
            "Linked credential is no longer present in the route document",
        ));
    }

    let validated = validate_route_document(document).map_err(|diag| {
        GatewayError::server_error(format!("validate reverse-synced route document: {diag}"))
    })?;
    let now = OffsetDateTime::now_utc();
    let meta = RevisionMetadata::from_validated(
        (sequence as u64).saturating_add(1),
        Some(parent_rev),
        RevisionActor::CredentialPoolAutomation,
        now,
        Some(message.to_string()),
        &validated,
    );
    let doc_out = serde_json::to_value(validated.document())
        .map_err(|error| GatewayError::server_error(error.to_string()))?;
    let meta_out = serde_json::to_value(&meta)
        .map_err(|error| GatewayError::server_error(error.to_string()))?;

    sqlx::query(
        r#"
        INSERT INTO gateway_route_config_revisions (
          namespace, revision_id, sequence, parent_revision_id, actor, message,
          document_json, metadata_json, document_digest, yaml_digest, created_at
        ) VALUES ($1, $2, $3, $4, 'credential-pool-automation', $5, $6, $7, $8, $9, $10)
        ON CONFLICT (namespace, revision_id) DO NOTHING
        "#,
    )
    .bind(namespace)
    .bind(meta.id())
    .bind(meta.sequence() as i64)
    .bind(meta.parent())
    .bind(meta.message())
    .bind(sqlx::types::Json(&doc_out))
    .bind(sqlx::types::Json(&meta_out))
    .bind(meta.document_digest())
    .bind(meta.yaml_digest())
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;

    sqlx::query(
        r#"
        UPDATE gateway_route_config_state
        SET active_revision_id = $2, sequence = $3, parent_revision_id = $4,
            actor = 'credential-pool-automation', message = $5, document_json = $6,
            metadata_json = $7, document_digest = $8, yaml_digest = $9, updated_at = $10
        WHERE namespace = $1
        "#,
    )
    .bind(namespace)
    .bind(meta.id())
    .bind(meta.sequence() as i64)
    .bind(meta.parent())
    .bind(meta.message())
    .bind(sqlx::types::Json(&doc_out))
    .bind(sqlx::types::Json(&meta_out))
    .bind(meta.document_digest())
    .bind(meta.yaml_digest())
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;

    let digest = pg_auth_material_digest(updated_payload);
    let expires_at = extract_effective_expiry(
        payload_secret_str(updated_payload, &["expires_at", "expiresAt"]),
        payload_secret_str(updated_payload, &["api_key", "apiKey"]),
    );
    sqlx::query(
        r#"
        UPDATE gateway_route_config_identity_links
        SET credential_version = $4, auth_material_digest = $5, token_expires_at = $6, updated_at = $7
        WHERE namespace = $1 AND entity_kind = 'credential'
          AND route_provider_id = $2 AND route_credential_id = $3
        "#,
    )
    .bind(namespace)
    .bind(&route_provider_id)
    .bind(&route_credential_id)
    .bind(prev_version + 1)
    .bind(&digest)
    .bind(expires_at)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;

    RouteConfigRedisRevision::new(meta, validated.document().clone())
        .map_err(|e| GatewayError::server_error(e.to_string()))
}

pub(crate) async fn publish_credential_revision(
    redis_pool: &RedisPool,
    namespace: &str,
    rev: RouteConfigRedisRevision,
) {
    if let Ok(redis_store) = RouteConfigRedisStore::new(namespace) {
        if redis_store.store_revision(redis_pool, &rev).await.is_ok() {
            let meta = rev.metadata();
            if let Ok(mut conn) = redis_pool.get().await {
                let _: Result<(), _> = redis::cmd("SET")
                    .arg(redis_store.keys().active_revision_key())
                    .arg(meta.id())
                    .query_async(&mut conn)
                    .await;
                let _: Result<i64, _> = redis::cmd("PUBLISH")
                    .arg(redis_store.keys().events_key())
                    .arg(meta.id())
                    .query_async(&mut conn)
                    .await;
            }
        }
    }
}

pub(crate) fn set_refresh_field(
    map: &mut serde_json::Map<String, Value>,
    snake: &str,
    camel: &str,
    value: &str,
) {
    let field = if map.contains_key(snake) {
        map.remove(camel);
        snake
    } else {
        camel
    };
    map.insert(field.to_owned(), Value::String(value.to_owned()));
}

#[test]
fn refresh_replaces_snake_case_without_leaving_stale_aliases() {
    let mut payload = serde_json::json!({"api_key":"old", "apiKey":"older"});
    set_refresh_field(payload.as_object_mut().unwrap(), "api_key", "apiKey", "new");
    assert_eq!(payload, serde_json::json!({"api_key":"new"}));
}
