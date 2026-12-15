//! SQLite serializes user feedback, scheduled checks and administrative changes.
//! A lease also prevents two local instances probing the same model at once.
use super::{now, schedule::Record};
use crate::{
    error::GatewayError,
    local_runtime::{storage_error, LocalRuntime},
    routing::config::{ModelInfo, RouteConfigSnapshot},
    state::AppState,
};
use serde::Serialize;
use sqlx::{sqlite::SqliteRow, Row, SqliteConnection};
use std::collections::{BTreeMap, HashSet};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS model_availability (
    model TEXT PRIMARY KEY, last_at INTEGER, failed_since INTEGER, next_at INTEGER,
    hidden INTEGER NOT NULL DEFAULT 0, via_fallback INTEGER NOT NULL DEFAULT 0,
    queued INTEGER NOT NULL DEFAULT 0, lease TEXT, lease_until INTEGER NOT NULL DEFAULT 0,
    invalidated INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS hidden_models ON model_availability(model) WHERE hidden=1;";

#[derive(Default, Serialize)]
pub(crate) struct View {
    #[serde(flatten)]
    record: Record,
    testing: bool,
    queued: bool,
}

fn record(row: &SqliteRow) -> Result<Record, sqlx::Error> {
    Ok(Record {
        last_at: row.try_get("last_at")?,
        failed_since: row.try_get("failed_since")?,
        next_at: row.try_get("next_at")?,
        hidden: row.try_get("hidden")?,
        via_fallback: row.try_get("via_fallback")?,
    })
}

pub(crate) async fn filter_published(
    state: &AppState,
    route: &RouteConfigSnapshot,
    models: &mut Vec<ModelInfo>,
) -> Result<(), GatewayError> {
    let Some(local) = &state.local_runtime else {
        return Ok(());
    };
    let hidden: HashSet<String> =
        sqlx::query_scalar("SELECT model FROM model_availability WHERE hidden=1")
            .fetch_all(&local.read_pool)
            .await
            .map_err(storage_error)?
            .into_iter()
            .collect();
    if !hidden.is_empty() {
        models.retain(|m| !hidden.contains(route.availability_id(&m.id)));
    }
    Ok(())
}

pub(crate) async fn status(state: &AppState) -> Result<BTreeMap<String, View>, GatewayError> {
    let Some(local) = &state.local_runtime else {
        return Ok(BTreeMap::new());
    };
    views(local, &state.route_config.snapshot())
        .await
        .map_err(storage_error)
}

async fn views(
    local: &LocalRuntime,
    route: &RouteConfigSnapshot,
) -> Result<BTreeMap<String, View>, sqlx::Error> {
    let mut models: BTreeMap<_, _> = route
        .availability_catalog()
        .iter()
        .map(|id| (id.clone(), View::default()))
        .collect();
    let at = now();
    for row in sqlx::query("SELECT * FROM model_availability")
        .fetch_all(&local.read_pool)
        .await?
    {
        if let Some(view) = models.get_mut(row.try_get::<&str, _>("model")?) {
            view.record = record(&row)?;
            view.testing = row.try_get::<i64, _>("lease_until")? > at;
            view.queued = row.try_get("queued")?;
        }
    }
    Ok(models)
}

pub(crate) async fn manage(state: &AppState, id: &str, reset: bool) -> Result<(), GatewayError> {
    let local = state
        .local_runtime
        .as_ref()
        .ok_or_else(|| GatewayError::bad_request("Local runtime required"))?;
    if !state
        .route_config
        .snapshot()
        .availability_catalog()
        .contains(id)
    {
        return Err(GatewayError::bad_request("Unknown or disabled text model"));
    }
    if reset {
        let at = now();
        let mut r = Record::default();
        r.restart(at);
        sqlx::query("UPDATE model_availability SET hidden=0, failed_since=?, next_at=?, queued=0, invalidated=1 WHERE model=? AND hidden=1")
            .bind(at).bind(r.next_at).bind(id).execute(&local.pool).await.map_err(storage_error)?;
    } else {
        sqlx::query(
            "INSERT INTO model_availability(model,queued) VALUES(?,1)
             ON CONFLICT(model) DO UPDATE SET queued=1 WHERE lease_until<=?",
        )
        .bind(id)
        .bind(now())
        .execute(&local.pool)
        .await
        .map_err(storage_error)?;
    }
    Ok(())
}

pub(super) struct Ticket {
    pub id: String,
    pub token: String,
    pub started: i64,
}

pub(super) async fn claim(
    local: &LocalRuntime,
    route: &RouteConfigSnapshot,
) -> Result<Option<Ticket>, sqlx::Error> {
    let at = now();
    let runnable: HashSet<String> = route
        .list_models()
        .into_iter()
        .map(|m| route.availability_id(&m.id).to_owned())
        .collect();
    let mut candidates: Vec<_> = views(local, route)
        .await?
        .into_iter()
        .filter(|(id, v)| !v.testing && (v.queued || (v.record.due(at) && runnable.contains(id))))
        .collect();
    candidates.sort_by(|(id_a, a), (id_b, b)| {
        (!a.queued, a.record.next_at.unwrap_or(i64::MAX), id_a).cmp(&(
            !b.queued,
            b.record.next_at.unwrap_or(i64::MAX),
            id_b,
        ))
    });
    for (id, _) in candidates.into_iter().take(8) {
        let token = uuid::Uuid::new_v4().to_string();
        // Check eligibility again under the write lock. No transaction spans a provider call.
        let result = sqlx::query(
            "INSERT INTO model_availability(model,lease,lease_until) VALUES(?,?,?)
            ON CONFLICT(model) DO UPDATE SET lease=excluded.lease,lease_until=excluded.lease_until,queued=0,invalidated=0
            WHERE lease_until<=? AND (queued=1 OR (next_at IS NULL AND last_at IS NULL) OR next_at<=?)",
        )
        .bind(&id)
        .bind(&token)
        .bind(at + 240)
        .bind(at)
        .bind(at)
        .execute(&local.pool)
        .await?;
        if result.rows_affected() == 1 {
            return Ok(Some(Ticket {
                id,
                token,
                started: at,
            }));
        }
    }
    Ok(None)
}

async fn save(
    db: &mut SqliteConnection,
    id: &str,
    r: Record,
    invalidate: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO model_availability(model,last_at,failed_since,next_at,hidden,via_fallback)
        VALUES(?,?,?,?,?,?) ON CONFLICT(model) DO UPDATE SET last_at=excluded.last_at,
        failed_since=excluded.failed_since,next_at=excluded.next_at,hidden=excluded.hidden,
        via_fallback=excluded.via_fallback,invalidated=invalidated OR ?,queued=CASE WHEN ? THEN 0 ELSE queued END")
        .bind(id).bind(r.last_at).bind(r.failed_since).bind(r.next_at).bind(r.hidden).bind(r.via_fallback)
        .bind(invalidate).bind(invalidate).execute(db).await?;
    Ok(())
}

pub(super) enum FinishOutcome {
    Cancel,
    Defer,
    Result(bool, bool),
}

// Cancel releases a lease without changing the last real result; Defer postpones re-probing.
pub(super) async fn finish(
    local: &LocalRuntime,
    id: &str,
    started: i64,
    ticket: Option<&str>,
    outcome: FinishOutcome,
) -> Result<(), sqlx::Error> {
    // Fast WAL read-pool check avoids single-connection BEGIN IMMEDIATE contention on
    // steady-state healthy traffic; any read error falls through to the write transaction.
    if let (None, FinishOutcome::Result(true, fallback)) = (ticket, &outcome) {
        let at = now();
        let already_fresh: Result<Option<bool>, _> = sqlx::query_scalar(
            "SELECT failed_since IS NULL AND hidden=0 AND queued=0 AND via_fallback=?
             AND last_at IS NOT NULL AND last_at>=? AND last_at<=? AND (lease_until<=? OR invalidated=1)
             FROM model_availability WHERE model=?",
        )
        .bind(*fallback)
        .bind(at - 60)
        .bind(at)
        .bind(at)
        .bind(id)
        .fetch_optional(&local.read_pool)
        .await;
        if matches!(already_fresh, Ok(Some(true))) {
            return Ok(());
        }
    }
    let mut tx = local.pool.begin_with("BEGIN IMMEDIATE").await?;
    let row = sqlx::query("SELECT * FROM model_availability WHERE model=?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let mut r = row.as_ref().map(record).transpose()?.unwrap_or_default();
    if let Some(token) = ticket {
        let Some(row) = row else { return Ok(()) };
        if row.try_get::<Option<&str>, _>("lease")? != Some(token) {
            return Ok(());
        }
        sqlx::query("UPDATE model_availability SET lease=NULL,lease_until=0 WHERE model=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if row.try_get::<bool, _>("invalidated")? {
            return tx.commit().await;
        }
    }
    match outcome {
        FinishOutcome::Cancel => {}
        FinishOutcome::Defer => {
            let at = now();
            if r.failed_since.is_some() || r.last_at.is_none() {
                r.next_at = Some(r.next_at.unwrap_or(0).max(at + 3600));
            }
            save(&mut tx, id, r, false).await?;
        }
        FinishOutcome::Result(success, fallback) => {
            let at = now();
            if success {
                r = Record::success(at, fallback);
            } else {
                r.fail(started, at, ticket.is_some());
            }
            save(&mut tx, id, r, ticket.is_none() && success).await?;
        }
    }
    tx.commit().await
}

#[cfg(test)]
mod tests;
