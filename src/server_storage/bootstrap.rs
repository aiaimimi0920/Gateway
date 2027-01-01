//! Startup route-config resolution for Server mode with PostgreSQL authority.

use super::reconcile::ReconcileRequest;
use super::reconcile_apply::apply_locked;
use super::schema::{authority_schema_ready, count_pg_provider_accounts, load_pg_active_revision};
use crate::console::redis_store::RouteConfigRedisStore;
use crate::routing::config::{ActiveConfigSource, RouteConfigStore};
use crate::runtime::load_route_config_from_path;
use deadpool_redis::Pool as RedisPool;
use sqlx::PgPool;
use std::path::Path;

pub async fn load_server_postgres_route_config(
    pg_pool: &PgPool,
    redis_pool: &RedisPool,
    yaml_path: &Path,
    namespace: &str,
) -> RouteConfigStore {
    let schema_ready = match authority_schema_ready(pg_pool).await {
        Ok(ready) => ready,
        Err(error) => {
            tracing::warn!(
                error = %error.message,
                "Failed to probe PostgreSQL route authority schema; refusing stale routes"
            );
            return RouteConfigStore::new();
        }
    };

    if !schema_ready {
        tracing::warn!(
            "PostgreSQL migration 013-gateway-server-route-authority.sql has not been applied; running in legacy fallback until migrated"
        );
        return load_route_config_from_path(redis_pool, yaml_path, namespace).await;
    }

    match load_pg_active_revision(pg_pool, namespace).await {
        Ok(Some(revision)) => {
            warm_redis_cache(redis_pool, namespace, &revision).await;
            match revision.into_store(ActiveConfigSource::Database) {
                Ok(store) => {
                    tracing::info!(
                        providers = store.provider_count(),
                        revision = %store.snapshot().revision().id(),
                        namespace,
                        "Loaded authoritative route config from PostgreSQL"
                    );
                    return store;
                }
                Err(error) => {
                    tracing::error!(
                        code = error.code(),
                        "Failed to compile authoritative PostgreSQL route config: {error}"
                    );
                    return RouteConfigStore::new();
                }
            }
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(
                error = %error.message,
                "Failed to load authoritative PostgreSQL route config; refusing stale routes"
            );
            return RouteConfigStore::new();
        }
    }

    let existing_pg_accounts = match count_pg_provider_accounts(pg_pool).await {
        Ok(count) => count,
        Err(error) => {
            tracing::error!(error = %error.message, "Cannot verify empty server storage; bootstrap skipped");
            return RouteConfigStore::new();
        }
    };
    if existing_pg_accounts > 0 {
        tracing::warn!(
            existing_pg_accounts,
            namespace,
            "PostgreSQL already has provider accounts without route authority state; explicit reconciliation is required (gateway reconcile-storage --dry-run)"
        );
        return load_route_config_from_path(redis_pool, yaml_path, namespace).await;
    }

    // Fresh empty server database: bootstrap PostgreSQL authority atomically from initial YAML if present.
    if let Ok(yaml_store) = RouteConfigStore::load_from_yaml(yaml_path) {
        if yaml_store.provider_count() > 0 {
            let doc = yaml_store.snapshot().document().clone();
            let req = ReconcileRequest {
                source_label: Some(format!("bootstrap:{}", yaml_path.display())),
                ..Default::default()
            };
            match apply_locked(pg_pool, redis_pool, namespace, &doc, &req, true).await {
                Ok(report) => {
                    tracing::info!(
                        providers = report.counts.yaml_providers,
                        revision = ?report.resulting_revision_id,
                        namespace,
                        "Bootstrapped empty PostgreSQL server storage from initial YAML"
                    );
                }
                Err(error) => {
                    tracing::warn!(
                        error = %error.message,
                        "Initial PostgreSQL bootstrap did not apply; checking for a concurrent winner"
                    );
                }
            }
            if let Ok(Some(revision)) = load_pg_active_revision(pg_pool, namespace).await {
                if let Ok(store) = revision.into_store(ActiveConfigSource::Database) {
                    return store;
                }
            }
            tracing::error!(namespace, "No usable PostgreSQL revision after bootstrap");
        }
    }

    RouteConfigStore::new()
}

async fn warm_redis_cache(
    redis_pool: &RedisPool,
    namespace: &str,
    revision: &crate::console::redis_store::RouteConfigRedisRevision,
) {
    let Ok(redis_store) = RouteConfigRedisStore::new(namespace) else {
        return;
    };
    let _ = redis_store.store_revision(redis_pool, revision).await;
    let Ok(mut conn) = redis_pool.get().await else {
        return;
    };
    if let Ok(doc) = serde_json::to_string(revision.document()) {
        let _: Result<(), _> = redis::cmd("SET")
            .arg(redis_store.keys().active_document_key())
            .arg(&doc)
            .query_async(&mut conn)
            .await;
    }
    let _: Result<(), _> = redis::cmd("SET")
        .arg(redis_store.keys().active_revision_key())
        .arg(revision.metadata().id())
        .query_async(&mut conn)
        .await;
}
