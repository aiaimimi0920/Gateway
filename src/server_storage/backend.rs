//! PostgreSQL-authoritative RouteConfig backend for Server mode.
//!
//! PostgreSQL owns the durable active revision, immutable revision log, and relational provider /
//! credential / capability / alias tables inside ONE ACID transaction. Redis acts strictly as
//! hot cache, pub/sub invalidation channel, and distributed refresh-grant coordinator.

use super::projection::{
    guard_refresh_freshness_in_tx, project_document_in_tx, ExplicitIdentityMap,
};
use super::schema::{authority_schema_ready, load_pg_active_revision};
use crate::console::persistence::TransactionRecord;
use crate::console::redis_store::{
    RouteConfigRedisActivationOutcome, RouteConfigRedisRevision, RouteConfigRedisSettlement,
    RouteConfigRedisStore, RouteConfigRedisStoreError,
};
use crate::console::revision::RevisionActor;
use crate::console::runtime::RouteConfigRedisBackend;
use crate::console::WriterLockGuard;
use crate::routing::config::ActiveConfigSource;
use async_trait::async_trait;
use deadpool_redis::Pool as RedisPool;
use sqlx::PgPool;
use time::OffsetDateTime;

#[derive(Clone, Debug)]
pub struct PostgresRouteConfigBackend {
    pg_pool: PgPool,
    redis_pool: RedisPool,
    redis_store: RouteConfigRedisStore,
    namespace: String,
}

impl PostgresRouteConfigBackend {
    pub fn new(
        pg_pool: PgPool,
        redis_pool: RedisPool,
        redis_store: RouteConfigRedisStore,
        namespace: impl Into<String>,
    ) -> Self {
        Self {
            pg_pool,
            redis_pool,
            redis_store,
            namespace: namespace.into(),
        }
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    async fn mirror_active_to_redis(&self, revision: &RouteConfigRedisRevision) {
        if let Err(error) = self
            .redis_store
            .store_revision(&self.redis_pool, revision)
            .await
        {
            tracing::warn!(
                code = error.code(),
                revision = %revision.metadata().id(),
                "Best-effort Redis revision cache write failed after PostgreSQL commit"
            );
            return;
        }
        let Ok(mut conn) = self.redis_pool.get().await else {
            return;
        };
        let active_doc = match serde_json::to_string(revision.document()) {
            Ok(doc) => doc,
            Err(_) => return,
        };
        let keys = self.redis_store.keys();
        let _: Result<(), _> = redis::cmd("SET")
            .arg(keys.active_document_key())
            .arg(&active_doc)
            .query_async(&mut conn)
            .await;
        if let Some(legacy) = keys.legacy_document_key() {
            let _: Result<(), _> = redis::cmd("SET")
                .arg(legacy)
                .arg(&active_doc)
                .query_async(&mut conn)
                .await;
        }
        let _: Result<(), _> = redis::cmd("SET")
            .arg(keys.active_revision_key())
            .arg(revision.metadata().id())
            .query_async(&mut conn)
            .await;
        let _: Result<i64, _> = redis::cmd("PUBLISH")
            .arg(keys.events_key())
            .arg(revision.metadata().id())
            .query_async(&mut conn)
            .await;
    }

    async fn invalidate_runtime_caches(&self, outcome: &super::projection::ProjectionOutcome) {
        let _ = crate::db::access::clear_access_projection_cache(&self.redis_pool).await;
        for account_id in &outcome.touched_account_ids {
            let _ = crate::redis::provider_sync::delete_cached_provider_payload(
                &self.redis_pool,
                account_id,
            )
            .await;
        }
        for account_id in &outcome.disabled_account_ids {
            let _ = crate::redis::provider_sync::delete_cached_provider_payload(
                &self.redis_pool,
                account_id,
            )
            .await;
            let _ = crate::db::clear_provider_runtime_keys(&self.redis_pool, account_id).await;
        }
        for cred_id in outcome
            .rotated_credential_ids
            .iter()
            .chain(outcome.disabled_credential_ids.iter())
        {
            let _ = crate::provider_runtime::clear_provider_credential_runtime_keys(
                &self.redis_pool,
                cred_id,
            )
            .await;
        }
    }
}

#[async_trait]
impl RouteConfigRedisBackend for PostgresRouteConfigBackend {
    fn active_source(&self) -> ActiveConfigSource {
        ActiveConfigSource::Database
    }

    async fn load_refresh_grant(
        &self,
        locator: &crate::console::refresh_grants::GrantLocator,
    ) -> Result<Option<crate::console::refresh_grants::GrantRecord>, RouteConfigRedisStoreError>
    {
        self.redis_store
            .load_refresh_grant(&self.redis_pool, locator)
            .await
    }

    async fn repair_refresh_grant_cache(
        &self,
        revision: &RouteConfigRedisRevision,
        record: &crate::console::refresh_grants::GrantRecord,
        transaction: &TransactionRecord,
    ) -> Result<(), RouteConfigRedisStoreError> {
        self.redis_store
            .repair_refresh_grant_cache(&self.redis_pool, revision, record, transaction)
            .await
    }

    async fn reserve_refresh_grant(
        &self,
        revision: &RouteConfigRedisRevision,
        request: &crate::console::refresh_grants::GrantRequest,
    ) -> Result<crate::console::refresh_grants::GrantReservation, RouteConfigRedisStoreError> {
        self.redis_store
            .reserve_refresh_grant(&self.redis_pool, revision, request)
            .await
    }

    async fn store_refresh_grant_receipt(
        &self,
        record: &crate::console::refresh_grants::GrantRecord,
        receipt: &crate::console::refresh_grants::GrantReceipt,
    ) -> Result<crate::console::refresh_grants::GrantRecord, RouteConfigRedisStoreError> {
        self.redis_store
            .store_refresh_grant_receipt(&self.redis_pool, record, receipt)
            .await
    }

    async fn store_refresh_grant_result(
        &self,
        record: &crate::console::refresh_grants::GrantRecord,
        result: &crate::console::refresh_grants::GrantResult,
    ) -> Result<crate::console::refresh_grants::GrantRecord, RouteConfigRedisStoreError> {
        self.redis_store
            .store_refresh_grant_result(&self.redis_pool, record, result)
            .await
    }

    async fn mark_refresh_grant_published(
        &self,
        revision: &RouteConfigRedisRevision,
        record: &crate::console::refresh_grants::GrantRecord,
    ) -> Result<crate::console::refresh_grants::GrantRecord, RouteConfigRedisStoreError> {
        self.redis_store
            .mark_refresh_grant_published(&self.redis_pool, revision, record)
            .await
    }

    async fn settle_transaction_locked(
        &self,
        _guard: &WriterLockGuard,
        record: &TransactionRecord,
    ) -> Result<RouteConfigRedisSettlement, RouteConfigRedisStoreError> {
        let ready = authority_schema_ready(&self.pg_pool)
            .await
            .map_err(|error| {
                RouteConfigRedisStoreError::unavailable(format!(
                    "PostgreSQL route authority schema check failed: {error}"
                ))
            })?;
        if !ready {
            // Schema 013 is not installed, so no PostgreSQL route revision could have activated.
            return Ok(RouteConfigRedisSettlement::Revoked);
        }
        let committed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM gateway_route_config_revisions WHERE namespace = $1 AND revision_id = $2)",
        )
        .bind(&self.namespace)
        .bind(record.new_revision())
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|error| {
            RouteConfigRedisStoreError::unavailable(format!(
                "PostgreSQL route revision settlement query failed: {error}"
            ))
        })?;
        if committed {
            Ok(RouteConfigRedisSettlement::Activated)
        } else {
            Ok(RouteConfigRedisSettlement::Revoked)
        }
    }

    async fn store_revision(
        &self,
        revision: &RouteConfigRedisRevision,
    ) -> Result<(), RouteConfigRedisStoreError> {
        // Best-effort cache warm; PostgreSQL transaction in activate_revision is authoritative.
        let _ = self
            .redis_store
            .store_revision(&self.redis_pool, revision)
            .await;
        Ok(())
    }

    async fn store_prepared_transaction(
        &self,
        record: &TransactionRecord,
    ) -> Result<(), RouteConfigRedisStoreError> {
        let _ = self
            .redis_store
            .store_prepared_transaction(&self.redis_pool, record)
            .await;
        Ok(())
    }

    async fn activate_revision(
        &self,
        expected_active_revision: Option<&str>,
        revision: &RouteConfigRedisRevision,
        _prepared_record: &TransactionRecord,
        _activated_record: &TransactionRecord,
    ) -> Result<RouteConfigRedisActivationOutcome, RouteConfigRedisStoreError> {
        let ready = authority_schema_ready(&self.pg_pool)
            .await
            .map_err(|error| {
                RouteConfigRedisStoreError::unavailable(format!(
                    "PostgreSQL route authority schema check failed: {error}"
                ))
            })?;
        if !ready {
            return Err(RouteConfigRedisStoreError::invalid_state(
                "PostgreSQL migration 013-gateway-server-route-authority.sql has not been applied; cannot commit server route configuration",
            ));
        }

        let mut tx = self.pg_pool.begin().await.map_err(|error| {
            RouteConfigRedisStoreError::unavailable(format!(
                "PostgreSQL route commit transaction start failed: {error}"
            ))
        })?;

        // Serialize concurrent commits on the same namespace even before the first state row exists.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext('gateway_route_config:' || $1))")
            .bind(&self.namespace)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                RouteConfigRedisStoreError::unavailable(format!(
                    "PostgreSQL route authority advisory lock failed: {error}"
                ))
            })?;

        let current_active: Option<String> = sqlx::query_scalar(
            "SELECT active_revision_id FROM gateway_route_config_state WHERE namespace = $1 FOR UPDATE",
        )
        .bind(&self.namespace)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            RouteConfigRedisStoreError::unavailable(format!(
                "PostgreSQL route authority lock failed: {error}"
            ))
        })?;

        match (expected_active_revision, current_active.as_deref()) {
            (Some(expected), Some(actual)) if expected == actual => {}
            (Some(_), Some(actual)) => {
                if actual == revision.metadata().id() {
                    tx.commit().await.map_err(|error| {
                        RouteConfigRedisStoreError::unavailable(error.to_string())
                    })?;
                    self.mirror_active_to_redis(revision).await;
                    return Ok(RouteConfigRedisActivationOutcome::AlreadyActive);
                }
                return Ok(RouteConfigRedisActivationOutcome::RevisionConflict {
                    actual: Some(actual.to_string()),
                });
            }
            (None, Some(actual)) => {
                if actual == revision.metadata().id() {
                    tx.commit().await.map_err(|error| {
                        RouteConfigRedisStoreError::unavailable(error.to_string())
                    })?;
                    self.mirror_active_to_redis(revision).await;
                    return Ok(RouteConfigRedisActivationOutcome::AlreadyActive);
                }
                return Ok(RouteConfigRedisActivationOutcome::RevisionConflict {
                    actual: Some(actual.to_string()),
                });
            }
            (_, None) => {
                // Prevent silent overwrite of pre-existing diverged PG providers before reconciliation.
                let existing_pg_accounts: i64 =
                    sqlx::query_scalar("SELECT count(*) FROM gateway_provider_accounts")
                        .fetch_one(&mut *tx)
                        .await
                        .map_err(|error| {
                            RouteConfigRedisStoreError::unavailable(error.to_string())
                        })?;
                if existing_pg_accounts > 0 {
                    return Err(RouteConfigRedisStoreError::invalid_state(
                        "Existing PostgreSQL provider accounts detected before route authority initialization; run server-storage reconcile preview/apply first",
                    ));
                }
            }
        }

        if matches!(
            revision.metadata().actor(),
            RevisionActor::CredentialPoolAutomation
        ) {
            guard_refresh_freshness_in_tx(&mut tx, &self.namespace, revision.document())
                .await
                .map_err(|error| RouteConfigRedisStoreError::invalid_state(error.message))?;
        }

        let now = OffsetDateTime::now_utc();
        let meta = revision.metadata();
        let document_json = serde_json::to_value(revision.document()).map_err(|error| {
            RouteConfigRedisStoreError::invalid_state(format!(
                "serialize route document JSON: {error}"
            ))
        })?;
        let metadata_json = serde_json::to_value(meta).map_err(|error| {
            RouteConfigRedisStoreError::invalid_state(format!(
                "serialize route metadata JSON: {error}"
            ))
        })?;
        let actor_str = serde_json::to_value(meta.actor())
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "management_token".to_string());

        sqlx::query(
            r#"
            INSERT INTO gateway_route_config_revisions (
              namespace, revision_id, sequence, parent_revision_id, actor, message,
              document_json, metadata_json, document_digest, yaml_digest, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            ON CONFLICT (namespace, revision_id) DO NOTHING
            "#,
        )
        .bind(&self.namespace)
        .bind(meta.id())
        .bind(meta.sequence() as i64)
        .bind(meta.parent())
        .bind(&actor_str)
        .bind(meta.message())
        .bind(sqlx::types::Json(&document_json))
        .bind(sqlx::types::Json(&metadata_json))
        .bind(meta.document_digest())
        .bind(meta.yaml_digest())
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            RouteConfigRedisStoreError::unavailable(format!(
                "PostgreSQL route revision insert failed: {error}"
            ))
        })?;

        sqlx::query(
            r#"
            INSERT INTO gateway_route_config_state (
              namespace, active_revision_id, sequence, parent_revision_id, actor, message,
              document_json, metadata_json, document_digest, yaml_digest, updated_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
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
        .bind(&self.namespace)
        .bind(meta.id())
        .bind(meta.sequence() as i64)
        .bind(meta.parent())
        .bind(&actor_str)
        .bind(meta.message())
        .bind(sqlx::types::Json(&document_json))
        .bind(sqlx::types::Json(&metadata_json))
        .bind(meta.document_digest())
        .bind(meta.yaml_digest())
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            RouteConfigRedisStoreError::unavailable(format!(
                "PostgreSQL route state upsert failed: {error}"
            ))
        })?;

        let outcome = project_document_in_tx(
            &mut tx,
            &self.namespace,
            revision.document(),
            &ExplicitIdentityMap::default(),
            now,
        )
        .await
        .map_err(|error| {
            RouteConfigRedisStoreError::invalid_state(format!(
                "PostgreSQL relational provider projection failed: {}",
                error.message
            ))
        })?;

        tx.commit().await.map_err(|error| {
            RouteConfigRedisStoreError::unavailable(format!(
                "PostgreSQL route authority commit failed: {error}"
            ))
        })?;

        self.mirror_active_to_redis(revision).await;
        self.invalidate_runtime_caches(&outcome).await;
        Ok(RouteConfigRedisActivationOutcome::Activated)
    }

    async fn load_active_revision(
        &self,
    ) -> Result<Option<RouteConfigRedisRevision>, RouteConfigRedisStoreError> {
        let active = load_pg_active_revision(&self.pg_pool, &self.namespace)
            .await
            .map_err(|error| RouteConfigRedisStoreError::unavailable(error.message))?;
        if let Some(revision) = &active {
            // Self-heal Redis cache after Redis restart/flush.
            self.mirror_active_to_redis(revision).await;
        }
        Ok(active)
    }
}
