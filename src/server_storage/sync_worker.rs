//! Multi-instance PostgreSQL route authority convergence loop.
//!
//! Periodically compares the local snapshot revision against PostgreSQL `active_revision_id`
//! (a single PK lookup) so sibling instances converge immediately after commits, concurrent
//! updates, or Redis restarts/pub-sub drops without relying solely on Redis memory.

use super::schema::load_pg_active_revision_id;
use crate::state::AppState;
use std::sync::Arc;
use std::time::Duration;

const SYNC_POLL_INTERVAL: Duration = Duration::from_secs(3);

/// Reconcile this instance's in-memory `RouteConfigStore` against PostgreSQL if behind.
pub async fn reconcile_if_behind(state: &AppState) -> Result<bool, crate::error::GatewayError> {
    let Some(pg_pool) = state.pg_pool.as_ref() else {
        return Ok(false);
    };
    let Some(runtime) = state.route_config_runtime.as_ref() else {
        return Ok(false);
    };
    let namespace = &state.config.console.redis_namespace;
    let Some(pg_rev) = load_pg_active_revision_id(pg_pool, namespace).await? else {
        return Ok(false);
    };
    if state.route_config.snapshot().revision().id() == pg_rev {
        return Ok(false);
    }
    match runtime.reconcile_from_redis().await {
        Ok(Some(snapshot)) => {
            tracing::info!(
                revision = %snapshot.revision().id(),
                providers = snapshot.provider_count(),
                "Converged in-memory route snapshot from PostgreSQL authority"
            );
            Ok(true)
        }
        Ok(None) => Ok(false),
        Err(error) => {
            tracing::warn!(
                code = error.code(),
                "Failed to reconcile route snapshot from PostgreSQL authority: {error}"
            );
            Ok(false)
        }
    }
}

pub async fn start_route_authority_sync_task(state: Arc<AppState>) {
    if state.pg_pool.is_none() || state.local_runtime.is_some() {
        return;
    }
    let mut interval = tokio::time::interval(SYNC_POLL_INTERVAL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = state.shutdown.wait() => break,
            _ = interval.tick() => {
                if let Err(error) = reconcile_if_behind(state.as_ref()).await {
                    tracing::debug!(
                        error = %error.message,
                        "Route authority poll cycle skipped"
                    );
                }
            }
        }
    }
}
