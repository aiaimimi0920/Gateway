//! Instance heartbeats isolate crash recovery from other live Gateway processes.
use super::{storage_error, LocalRuntime};
use crate::{error::GatewayError, state::AppState};
use std::{sync::Arc, time::Duration};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
#[cfg(test)]
mod storage_tests;

// Keep the predicates and age expression aligned with the partial indexes;
// this work runs under the SQLite writer lock even when there is nothing to clean up.
pub(super) const AUDIT_INDEXES: &str =
    "CREATE INDEX IF NOT EXISTS audit_recent_id ON request_audits(created DESC, id DESC);
     CREATE INDEX IF NOT EXISTS audit_payload_status_recent ON request_audits(json_extract(payload,'$.status'), created DESC, id DESC);
     CREATE INDEX IF NOT EXISTS audit_provider_created ON request_audits(json_extract(payload, '$.providerAccountId'), created DESC, id DESC) WHERE json_extract(payload, '$.providerAccountId') IS NOT NULL;
     CREATE INDEX IF NOT EXISTS audit_running_owner ON request_audits(owner) WHERE status = 'running';
     CREATE INDEX IF NOT EXISTS audit_retention_age ON request_audits(julianday(created)) WHERE status != 'running';
     CREATE INDEX IF NOT EXISTS audit_diagnostic_age ON request_audits(julianday(created))
       WHERE status != 'running' AND json_type(payload,'$.analysisProfile') IS NOT NULL;
     CREATE INDEX IF NOT EXISTS audit_completed_trace_age ON request_audits(julianday(created))
       WHERE status = 'completed' AND json_type(payload,'$.routeTrace.selectedCandidate') IS NOT NULL
         AND json_type(payload,'$.routeTrace.lumaReconciliation') IS NULL;
     CREATE INDEX IF NOT EXISTS audit_luma_pending ON request_audits(created) WHERE json_extract(payload, '$.routeTrace.lumaReconciliation.state') = 'pending';
     CREATE INDEX IF NOT EXISTS credential_model_states_updated ON credential_model_states(updated DESC);
     CREATE INDEX IF NOT EXISTS refill_tasks_expiry_lease ON refill_tasks(expires, lease_until);";

pub(super) const CANCEL_ORPHANED_AUDITS: &str = "UPDATE request_audits SET status = 'cancelled',
    payload = json_set(payload, '$.status', 'cancelled', '$.completedAt', ?, '$.updatedAt', ?,
        '$.errorSummary', 'Gateway instance stopped before request completion')
    WHERE status = 'running' AND owner NOT IN (SELECT id FROM runtime_instances)";

pub(super) const PRUNE_EXPIRED_AUDITS: &str =
    "DELETE FROM request_audits WHERE id IN (SELECT id FROM request_audits
    WHERE status != 'running' AND julianday(created) < julianday('now', '-90 days') LIMIT 500)";

// JSON null is also an indexed profile. Freeze both independent age windows before
// changing either index, then rewrite each row (and fire its rollup trigger) once.
// Materialize only rowids, never a batch of potentially large diagnostic payloads.
const SLIM_AGED_AUDITS: &str = "
    WITH profiles AS MATERIALIZED (
        SELECT rowid AS rid FROM request_audits
        WHERE status != 'running' AND json_type(payload,'$.analysisProfile') IS NOT NULL
          AND julianday(created) < julianday('now','-7 days')
        ORDER BY julianday(created) LIMIT 200
    ), traces AS MATERIALIZED (
        SELECT rowid AS rid FROM request_audits
        WHERE status = 'completed'
          AND json_type(payload,'$.routeTrace.selectedCandidate') IS NOT NULL
          AND json_type(payload,'$.routeTrace.lumaReconciliation') IS NULL
          AND julianday(created) < julianday('now','-7 days')
        ORDER BY julianday(created) LIMIT 300
    )
    UPDATE request_audits SET payload = CASE
        WHEN rowid IN (SELECT rid FROM traces) THEN json_set(
            CASE WHEN rowid IN (SELECT rid FROM profiles)
                 THEN json_remove(payload,'$.analysisProfile') ELSE payload END,
            '$.routeTrace', json_patch(json('{}'), json_object(
                'realCredentialRef', json_extract(payload, '$.routeTrace.realCredentialRef'),
                'providerLabel', json_extract(payload, '$.routeTrace.selectedCandidate.providerLabel'),
                'routeAttemptCount', payload -> '$.routeTrace.routeAttemptCount',
                'networkTraffic', payload -> '$.routeTrace.networkTraffic'
            ))
        )
        ELSE json_remove(payload,'$.analysisProfile')
    END WHERE rowid IN (SELECT rid FROM profiles UNION SELECT rid FROM traces)";

const INSTANCE_LEASE_TTL_SECS: i64 = 300;
pub(super) const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(60);

impl LocalRuntime {
    pub(crate) async fn maintain(&self) -> Result<(), GatewayError> {
        let now = OffsetDateTime::now_utc().unix_timestamp();

        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage_error)?;
        sqlx::query(
            "INSERT INTO runtime_instances(id, heartbeat) VALUES (?, ?)
            ON CONFLICT(id) DO UPDATE SET heartbeat = excluded.heartbeat",
        )
        .bind(&self.owner)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(storage_error)?;
        sqlx::query("DELETE FROM runtime_instances WHERE heartbeat < ?")
            .bind(now - INSTANCE_LEASE_TTL_SECS)
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        super::access_balances::cleanup(&mut tx).await?;
        let time = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .expect("timestamp");
        sqlx::query(CANCEL_ORPHANED_AUDITS)
            .bind(&time)
            .bind(&time)
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        // Prune in small batches so housekeeping cannot hold the writer lock for an unbounded interval.
        sqlx::query(PRUNE_EXPIRED_AUDITS)
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        // Keep attribution, attempt count and bounded traffic counters for
        // the whole audit lifetime while dropping bulky candidate diagnostics.
        sqlx::query(SLIM_AGED_AUDITS)
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        let free: i64 = sqlx::query_scalar("PRAGMA freelist_count")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage_error)?;
        if free > 0 {
            sqlx::query("PRAGMA incremental_vacuum(64)")
                .execute(&mut *tx)
                .await
                .map_err(storage_error)?;
        }
        tx.commit().await.map_err(storage_error)?;
        self.prune_refill_tasks().await
    }

    pub(super) async fn retire(&self) -> Result<(), GatewayError> {
        let now = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .expect("timestamp");
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage_error)?;
        sqlx::query(
            "UPDATE request_audits SET status = 'cancelled',
            payload = json_set(payload, '$.status', 'cancelled', '$.completedAt', ?, '$.updatedAt', ?)
            WHERE owner = ? AND status = 'running'",
        )
        .bind(&now)
        .bind(&now)
        .bind(&self.owner)
        .execute(&mut *tx)
        .await
        .map_err(storage_error)?;
        sqlx::query("DELETE FROM runtime_instances WHERE id = ?")
            .bind(&self.owner)
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        super::access_balances::cleanup(&mut tx).await?;
        tx.commit().await.map_err(storage_error)
    }
}

pub fn spawn_maintenance(state: &Arc<AppState>) {
    if state.local_runtime.is_none() {
        return;
    }
    let weak = Arc::downgrade(state);
    let stop = state.lifecycle.local_maintenance_stop.clone();
    state.lifecycle.background_tasks.spawn(
        crate::runtime::background_tasks::Worker::LocalMaintenance,
        &state.lifecycle.local_maintenance_stop,
        async move {
            let mut interval = tokio::time::interval(HEARTBEAT_INTERVAL);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            // LocalRuntime::open already ran maintain() synchronously before spawning this worker.
            interval.tick().await;
            loop {
                tokio::select! {
                    biased;
                    _ = stop.wait() => break,
                    _ = interval.tick() => {},
                }
                let Some(state) = weak.upgrade() else {
                    break;
                };
                if let Some(local) = &state.local_runtime {
                    if local.pool.is_closed() {
                        break;
                    }
                    if let Err(error) = local.maintain().await {
                        tracing::warn!(code = ?error.code, "Local runtime maintenance failed");
                    }
                }
            }
        },
    );
}
