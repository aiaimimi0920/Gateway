//! Dry-run preview, transactional apply with backup snapshot, and atomic rollback for Server storage.

use super::projection::project_document_in_tx;
use super::reconcile::build_reconciliation_plan;
use super::reconcile_backup::{
    capture_backup_snapshot, lock_projection_tables, projection_digest, prune_post_migration_rows,
    restore_capabilities, restore_model_aliases, restore_platform_access,
    restore_provider_accounts, restore_provider_credentials, MigrationBackupSnapshot,
};
use super::reconcile_models::{
    load_access_key_visibility, ReconcileRequest, ReconciliationReport, RollbackResult,
};
use super::schema::authority_schema_ready;
use crate::console::document::validate_route_document;
use crate::console::redis_store::{RouteConfigRedisRevision, RouteConfigRedisStore};
use crate::console::revision::{RevisionActor, RevisionMetadata};
use crate::db::access::{bump_all_access_projection_versions, clear_access_projection_cache};
use crate::db::map_db_error;
use crate::error::GatewayError;
use crate::routing::config::RouteConfigYaml;
use deadpool_redis::Pool as RedisPool;
use serde_json::Value;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;
use uuid::Uuid;

pub async fn preview_reconciliation(
    pg_pool: &PgPool,
    namespace: &str,
    document: &RouteConfigYaml,
    request: &ReconcileRequest,
) -> Result<ReconciliationReport, GatewayError> {
    let ready = authority_schema_ready(pg_pool).await?;
    let mut tx = pg_pool.begin().await.map_err(map_db_error)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    let mut planned =
        build_reconciliation_plan(&mut tx, namespace, document, request, true, ready).await?;
    if ready {
        if let Ok(validated) = validate_route_document(planned.merged_document.clone()) {
            let current_digest: Option<String> = sqlx::query_scalar(
                "SELECT document_digest FROM gateway_route_config_state WHERE namespace = $1",
            )
            .bind(namespace)
            .fetch_optional(&mut *tx)
            .await
            .map_err(map_db_error)?;
            if current_digest.as_deref() == Some(validated.document_digest())
                && planned.report.counts.providers_to_create == 0
                && planned.report.counts.credentials_to_create == 0
                && planned.report.counts.credentials_promote_yaml == 0
                && planned.report.counts.blocking_conflicts == 0
            {
                planned.report.already_in_sync = true;
            }
        }
    }
    tx.commit().await.map_err(map_db_error)?;
    Ok(planned.report)
}

pub async fn apply_reconciliation(
    pg_pool: &PgPool,
    redis_pool: &RedisPool,
    namespace: &str,
    document: &RouteConfigYaml,
    request: &ReconcileRequest,
) -> Result<ReconciliationReport, GatewayError> {
    apply_locked(pg_pool, redis_pool, namespace, document, request, false).await
}

pub(super) async fn apply_locked(
    pg_pool: &PgPool,
    redis_pool: &RedisPool,
    namespace: &str,
    document: &RouteConfigYaml,
    request: &ReconcileRequest,
    bootstrap: bool,
) -> Result<ReconciliationReport, GatewayError> {
    if !authority_schema_ready(pg_pool).await? {
        return Err(GatewayError::service_unavailable(
            "PostgreSQL migration 013-gateway-server-route-authority.sql must be applied before reconciliation",
        )
        .with_code("server_route_authority_migration_required"));
    }

    let mut tx = pg_pool.begin().await.map_err(map_db_error)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('gateway_route_config:' || $1))")
        .bind(namespace)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

    let existing_state = sqlx::query(
        r#"
        SELECT active_revision_id, sequence, document_digest
        FROM gateway_route_config_state
        WHERE namespace = $1
        FOR UPDATE
        "#,
    )
    .bind(namespace)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_error)?;

    lock_projection_tables(&mut tx).await?;
    if bootstrap
        && (existing_state.is_some()
            || sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM gateway_provider_accounts)",
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_error)?)
    {
        return Err(GatewayError::conflict("Server storage is no longer empty"));
    }
    let mut planned =
        build_reconciliation_plan(&mut tx, namespace, document, request, false, true).await?;
    if !planned.report.can_apply {
        return Err(GatewayError::conflict(format!(
            "Reconciliation has {} blocking conflict(s); inspect preview report and supply explicit overrides or conflictPolicy",
            planned.report.counts.blocking_conflicts
        )).with_code("reconciliation_conflicts_present"));
    }
    let validated = validate_route_document(planned.merged_document.clone()).map_err(|diag| {
        GatewayError::bad_request(format!("Merged route document failed validation: {diag}"))
            .with_code("console_route_validation_failed")
    })?;
    let (parent_rev, next_seq, existing_digest) = match existing_state {
        Some(row) => (
            Some(row.get::<String, _>("active_revision_id")),
            (row.get::<i64, _>("sequence") as u64).saturating_add(1),
            Some(row.get::<String, _>("document_digest")),
        ),
        None => (None, 1, None),
    };

    if existing_digest.as_deref() == Some(validated.document_digest())
        && planned.report.counts.providers_to_create == 0
        && planned.report.counts.credentials_to_create == 0
        && planned.report.counts.credentials_promote_yaml == 0
    {
        tx.commit().await.map_err(map_db_error)?;
        planned.report.already_in_sync = true;
        planned.report.resulting_revision_id = parent_rev;
        return Ok(planned.report);
    }

    let now = OffsetDateTime::now_utc();
    let backup_id = format!("mig-{}", Uuid::new_v4());
    let backup_snapshot = capture_backup_snapshot(&mut tx, namespace).await?;
    let summary_json = serde_json::to_value(&planned.report)
        .map_err(|error| GatewayError::server_error(error.to_string()))?;
    let mut snapshot_json = serde_json::to_value(&backup_snapshot)
        .map_err(|error| GatewayError::server_error(error.to_string()))?;

    let metadata = RevisionMetadata::from_validated(
        next_seq,
        parent_rev,
        RevisionActor::ManagementToken,
        now,
        Some(format!(
            "Reconcile server storage ({}) [backup={backup_id}]",
            planned.report.source_label
        )),
        &validated,
    );
    let doc_json = serde_json::to_value(validated.document())
        .map_err(|error| GatewayError::server_error(error.to_string()))?;
    let meta_json = serde_json::to_value(&metadata)
        .map_err(|error| GatewayError::server_error(error.to_string()))?;

    sqlx::query(
        r#"
        INSERT INTO gateway_route_config_revisions (
          namespace, revision_id, sequence, parent_revision_id, actor, message,
          document_json, metadata_json, document_digest, yaml_digest, created_at
        ) VALUES ($1, $2, $3, $4, 'management-token', $5, $6, $7, $8, $9, $10)
        ON CONFLICT (namespace, revision_id) DO NOTHING
        "#,
    )
    .bind(namespace)
    .bind(metadata.id())
    .bind(metadata.sequence() as i64)
    .bind(metadata.parent())
    .bind(metadata.message())
    .bind(sqlx::types::Json(&doc_json))
    .bind(sqlx::types::Json(&meta_json))
    .bind(metadata.document_digest())
    .bind(metadata.yaml_digest())
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    sqlx::query(
        r#"
        INSERT INTO gateway_route_config_state (
          namespace, active_revision_id, sequence, parent_revision_id, actor, message,
          document_json, metadata_json, document_digest, yaml_digest, updated_at
        ) VALUES ($1, $2, $3, $4, 'management-token', $5, $6, $7, $8, $9, $10)
        ON CONFLICT (namespace) DO UPDATE SET
          active_revision_id = EXCLUDED.active_revision_id,
          sequence = EXCLUDED.sequence,
          parent_revision_id = EXCLUDED.parent_revision_id,
          actor = EXCLUDED.actor,
          message = EXCLUDED.message,
          document_json = EXCLUDED.document_json,
          metadata_json = EXCLUDED.metadata_json,
          document_digest = EXCLUDED.document_digest,
          yaml_digest = EXCLUDED.yaml_digest,
          updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(namespace)
    .bind(metadata.id())
    .bind(metadata.sequence() as i64)
    .bind(metadata.parent())
    .bind(metadata.message())
    .bind(sqlx::types::Json(&doc_json))
    .bind(sqlx::types::Json(&meta_json))
    .bind(metadata.document_digest())
    .bind(metadata.yaml_digest())
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    let outcome = project_document_in_tx(
        &mut tx,
        namespace,
        validated.document(),
        &planned.explicit_map,
        now,
    )
    .await?;
    snapshot_json["appliedDigest"] = Value::String(projection_digest(&mut tx, namespace).await?);
    sqlx::query(
        r#"
        INSERT INTO gateway_route_config_migration_backups (
          id, namespace, source_label, status, summary_json, snapshot_json, created_at, applied_at
        ) VALUES ($1, $2, $3, 'applied', $4, $5, $6, $6)
        "#,
    )
    .bind(&backup_id)
    .bind(namespace)
    .bind(&planned.report.source_label)
    .bind(sqlx::types::Json(&summary_json))
    .bind(sqlx::types::Json(&snapshot_json))
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;
    planned.report.access_key_visibility = load_access_key_visibility(&mut tx).await?;
    tx.commit().await.map_err(map_db_error)?;

    if let Ok(redis_store) = RouteConfigRedisStore::new(namespace) {
        if let Ok(rev) =
            RouteConfigRedisRevision::new(metadata.clone(), validated.document().clone())
        {
            let _ = redis_store.store_revision(redis_pool, &rev).await;
            if let Ok(mut conn) = redis_pool.get().await {
                if let Ok(doc_str) = serde_json::to_string(validated.document()) {
                    let _: Result<(), _> = redis::cmd("SET")
                        .arg(redis_store.keys().active_document_key())
                        .arg(&doc_str)
                        .query_async(&mut conn)
                        .await;
                }
                let _: Result<(), _> = redis::cmd("SET")
                    .arg(redis_store.keys().active_revision_key())
                    .arg(metadata.id())
                    .query_async(&mut conn)
                    .await;
                let _: Result<i64, _> = redis::cmd("PUBLISH")
                    .arg(redis_store.keys().events_key())
                    .arg(metadata.id())
                    .query_async(&mut conn)
                    .await;
            }
        }
    }
    let _ = clear_access_projection_cache(redis_pool).await;
    for cred_id in &outcome.rotated_credential_ids {
        let _ =
            crate::provider_runtime::clear_provider_credential_runtime_keys(redis_pool, cred_id)
                .await;
    }

    planned.report.backup_id = Some(backup_id);
    planned.report.resulting_revision_id = Some(metadata.id().to_string());
    Ok(planned.report)
}

pub async fn rollback_reconciliation(
    pg_pool: &PgPool,
    redis_pool: &RedisPool,
    namespace: &str,
    backup_id: &str,
) -> Result<RollbackResult, GatewayError> {
    if !authority_schema_ready(pg_pool).await? {
        return Err(GatewayError::service_unavailable(
            "PostgreSQL migration 013-gateway-server-route-authority.sql is not applied",
        ));
    }
    let mut tx = pg_pool.begin().await.map_err(map_db_error)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('gateway_route_config:' || $1))")
        .bind(namespace)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    let row = sqlx::query(
        r#"
        SELECT snapshot_json, status
        FROM gateway_route_config_migration_backups
        WHERE id = $1 AND namespace = $2
        FOR UPDATE
        "#,
    )
    .bind(backup_id)
    .bind(namespace)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_error)?
    .ok_or_else(|| GatewayError::not_found(format!("Migration backup '{backup_id}' not found")))?;

    if row.get::<String, _>("status") != "applied" {
        return Err(GatewayError::conflict("Migration backup is not active"));
    }
    sqlx::query("SELECT 1 FROM gateway_route_config_state WHERE namespace = $1 FOR UPDATE")
        .bind(namespace)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    lock_projection_tables(&mut tx).await?;
    let snapshot_val: sqlx::types::Json<Value> = row.get("snapshot_json");
    let current = projection_digest(&mut tx, namespace).await?;
    if snapshot_val.0["appliedDigest"].as_str() != Some(current.as_str()) {
        return Err(GatewayError::conflict(
            "Cannot verify unchanged migration state; automatic rollback refused",
        )
        .with_code("migration_rollback_conflict"));
    }
    let snapshot: MigrationBackupSnapshot =
        serde_json::from_value(snapshot_val.0).map_err(|error| {
            GatewayError::server_error(format!("corrupt migration backup snapshot: {error}"))
        })?;

    prune_post_migration_rows(&mut tx, &snapshot).await?;
    let restored_accounts = restore_provider_accounts(&mut tx, &snapshot.provider_accounts).await?;
    let restored_credentials =
        restore_provider_credentials(&mut tx, &snapshot.provider_credentials).await?;
    let restored_capabilities =
        restore_capabilities(&mut tx, &snapshot.provider_capabilities).await?;
    let restored_platform_access =
        restore_platform_access(&mut tx, &snapshot.platform_access).await?;
    let restored_aliases = restore_model_aliases(&mut tx, &snapshot.model_aliases).await?;

    sqlx::query("DELETE FROM gateway_route_config_identity_links WHERE namespace = $1")
        .bind(namespace)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    for link in &snapshot.identity_links {
        sqlx::query(
            r#"
            INSERT INTO gateway_route_config_identity_links
            SELECT * FROM jsonb_populate_record(NULL::gateway_route_config_identity_links, $1)
            "#,
        )
        .bind(sqlx::types::Json(link))
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    }

    sqlx::query("DELETE FROM gateway_route_config_state WHERE namespace = $1")
        .bind(namespace)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
    let restored_revision_id = if let Some(state_val) = &snapshot.route_state {
        sqlx::query(
            r#"
            INSERT INTO gateway_route_config_state
            SELECT * FROM jsonb_populate_record(NULL::gateway_route_config_state, $1)
            "#,
        )
        .bind(sqlx::types::Json(state_val))
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;
        state_val
            .get("active_revision_id")
            .and_then(Value::as_str)
            .map(str::to_string)
    } else {
        None
    };

    let now = OffsetDateTime::now_utc();
    sqlx::query(
        "UPDATE gateway_route_config_migration_backups SET status = 'rolled_back', rolled_back_at = $2 WHERE id = $1",
    )
    .bind(backup_id)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(map_db_error)?;

    bump_all_access_projection_versions(&mut tx, now).await?;
    tx.commit().await.map_err(map_db_error)?;
    let _ = clear_access_projection_cache(redis_pool).await;
    if let Ok(redis_store) = RouteConfigRedisStore::new(namespace) {
        if let Ok(mut conn) = redis_pool.get().await {
            let _: Result<(), _> = redis::cmd("DEL")
                .arg(redis_store.keys().active_revision_key())
                .arg(redis_store.keys().active_document_key())
                .query_async(&mut conn)
                .await;
            if let Some(rev_id) = &restored_revision_id {
                let _: Result<i64, _> = redis::cmd("PUBLISH")
                    .arg(redis_store.keys().events_key())
                    .arg(rev_id)
                    .query_async(&mut conn)
                    .await;
            }
        }
    }

    Ok(RollbackResult {
        backup_id: backup_id.to_string(),
        namespace: namespace.to_string(),
        restored_revision_id,
        restored_accounts,
        restored_credentials,
        restored_capabilities,
        restored_platform_access,
        restored_aliases,
    })
}
