//! Transactional pre-migration snapshot capture and FK-safe restore helpers.

use crate::db::map_db_error;
use crate::error::GatewayError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct MigrationBackupSnapshot {
    pub route_state: Option<Value>,
    pub identity_links: Vec<Value>,
    pub provider_accounts: Vec<Value>,
    pub provider_credentials: Vec<Value>,
    pub provider_capabilities: Vec<Value>,
    pub platform_access: Vec<Value>,
    pub model_aliases: Vec<Value>,
}

pub(crate) async fn capture_backup_snapshot(
    tx: &mut Transaction<'_, Postgres>,
    namespace: &str,
) -> Result<MigrationBackupSnapshot, GatewayError> {
    let route_state: Option<sqlx::types::Json<Value>> = sqlx::query_scalar(
        "SELECT to_jsonb(t) FROM gateway_route_config_state t WHERE namespace = $1",
    )
    .bind(namespace)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_db_error)?;

    Ok(MigrationBackupSnapshot {
        route_state: route_state.map(|j| j.0),
        identity_links: dump_rows_filtered(
            tx,
            "SELECT to_jsonb(t) FROM gateway_route_config_identity_links t WHERE namespace = $1",
            namespace,
        )
        .await?,
        provider_accounts: dump_rows(tx, "SELECT to_jsonb(t) FROM gateway_provider_accounts t")
            .await?,
        provider_credentials: dump_rows(
            tx,
            "SELECT to_jsonb(t) FROM gateway_provider_credentials t",
        )
        .await?,
        provider_capabilities: dump_rows(
            tx,
            "SELECT to_jsonb(t) FROM gateway_provider_capability_catalog t",
        )
        .await?,
        platform_access: dump_rows(
            tx,
            "SELECT to_jsonb(t) FROM gateway_platform_access_catalog t",
        )
        .await?,
        model_aliases: dump_rows(tx, "SELECT to_jsonb(t) FROM gateway_model_aliases t").await?,
    })
}

async fn dump_rows(
    tx: &mut Transaction<'_, Postgres>,
    sql: &'static str,
) -> Result<Vec<Value>, GatewayError> {
    let rows: Vec<sqlx::types::Json<Value>> = sqlx::query_scalar(sql)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_db_error)?;
    Ok(rows.into_iter().map(|j| j.0).collect())
}

async fn dump_rows_filtered(
    tx: &mut Transaction<'_, Postgres>,
    sql: &'static str,
    bind: &str,
) -> Result<Vec<Value>, GatewayError> {
    let rows: Vec<sqlx::types::Json<Value>> = sqlx::query_scalar(sql)
        .bind(bind)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_db_error)?;
    Ok(rows.into_iter().map(|j| j.0).collect())
}

pub(crate) async fn prune_post_migration_rows(
    tx: &mut Transaction<'_, Postgres>,
    snapshot: &MigrationBackupSnapshot,
) -> Result<(), GatewayError> {
    let keep = |rows: &[Value]| -> Vec<String> {
        rows.iter()
            .filter_map(|v| v.get("id").and_then(Value::as_str).map(str::to_string))
            .collect()
    };
    // Delete bottom-up (children before parents) so both RESTRICT and CASCADE FKs succeed cleanly.
    sqlx::query("DELETE FROM gateway_model_aliases WHERE NOT (id = ANY($1))")
        .bind(keep(&snapshot.model_aliases))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    sqlx::query("DELETE FROM gateway_platform_access_catalog WHERE NOT (id = ANY($1))")
        .bind(keep(&snapshot.platform_access))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    sqlx::query("DELETE FROM gateway_provider_capability_catalog WHERE NOT (id = ANY($1))")
        .bind(keep(&snapshot.provider_capabilities))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    sqlx::query("DELETE FROM gateway_provider_credentials WHERE NOT (id = ANY($1))")
        .bind(keep(&snapshot.provider_credentials))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    sqlx::query("DELETE FROM gateway_provider_accounts WHERE NOT (id = ANY($1))")
        .bind(keep(&snapshot.provider_accounts))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    Ok(())
}

pub(crate) async fn restore_provider_accounts(
    tx: &mut Transaction<'_, Postgres>,
    rows: &[Value],
) -> Result<usize, GatewayError> {
    for row in rows {
        sqlx::query(
            r#"
            INSERT INTO gateway_provider_accounts
            SELECT * FROM jsonb_populate_record(NULL::gateway_provider_accounts, $1)
            ON CONFLICT (id) DO UPDATE SET
              label = EXCLUDED.label,
              service_provider_key = EXCLUDED.service_provider_key,
              service_provider_label = EXCLUDED.service_provider_label,
              adapter = EXCLUDED.adapter,
              protocol_family = EXCLUDED.protocol_family,
              protocol_profile = EXCLUDED.protocol_profile,
              status = EXCLUDED.status,
              payload_inline = EXCLUDED.payload_inline,
              payload_object_key = EXCLUDED.payload_object_key,
              storage_mode = EXCLUDED.storage_mode,
              cooldown_until = EXCLUDED.cooldown_until,
              last_error = EXCLUDED.last_error,
              failure_count = EXCLUDED.failure_count,
              execution_mode = EXCLUDED.execution_mode,
              endpoint_execution_modes = EXCLUDED.endpoint_execution_modes,
              updated_at = EXCLUDED.updated_at,
              archived_at = EXCLUDED.archived_at
            "#,
        )
        .bind(sqlx::types::Json(row))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    }
    Ok(rows.len())
}

pub(crate) async fn restore_provider_credentials(
    tx: &mut Transaction<'_, Postgres>,
    rows: &[Value],
) -> Result<usize, GatewayError> {
    for row in rows {
        sqlx::query(
            r#"
            INSERT INTO gateway_provider_credentials
            SELECT * FROM jsonb_populate_record(NULL::gateway_provider_credentials, $1)
            ON CONFLICT (id) DO UPDATE SET
              provider_account_id = EXCLUDED.provider_account_id,
              label = EXCLUDED.label,
              status = EXCLUDED.status,
              payload_inline = EXCLUDED.payload_inline,
              payload_object_key = EXCLUDED.payload_object_key,
              storage_mode = EXCLUDED.storage_mode,
              cooldown_until = EXCLUDED.cooldown_until,
              last_error = EXCLUDED.last_error,
              failure_count = EXCLUDED.failure_count,
              updated_at = EXCLUDED.updated_at,
              archived_at = EXCLUDED.archived_at
            "#,
        )
        .bind(sqlx::types::Json(row))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    }
    Ok(rows.len())
}

pub(crate) async fn restore_capabilities(
    tx: &mut Transaction<'_, Postgres>,
    rows: &[Value],
) -> Result<usize, GatewayError> {
    for row in rows {
        sqlx::query(
            r#"
            INSERT INTO gateway_provider_capability_catalog
            SELECT * FROM jsonb_populate_record(NULL::gateway_provider_capability_catalog, $1)
            ON CONFLICT (id) DO UPDATE SET
              upstream_model = EXCLUDED.upstream_model,
              enabled = EXCLUDED.enabled,
              updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(sqlx::types::Json(row))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    }
    Ok(rows.len())
}

pub(crate) async fn restore_platform_access(
    tx: &mut Transaction<'_, Postgres>,
    rows: &[Value],
) -> Result<usize, GatewayError> {
    for row in rows {
        sqlx::query(
            r#"
            INSERT INTO gateway_platform_access_catalog
            SELECT * FROM jsonb_populate_record(NULL::gateway_platform_access_catalog, $1)
            ON CONFLICT (id) DO UPDATE SET
              upstream_model = EXCLUDED.upstream_model,
              platform_tier = EXCLUDED.platform_tier,
              status = EXCLUDED.status,
              operator_weight = EXCLUDED.operator_weight,
              routing_priority = EXCLUDED.routing_priority,
              enabled_for_sale = EXCLUDED.enabled_for_sale,
              updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(sqlx::types::Json(row))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    }
    Ok(rows.len())
}

pub(crate) async fn restore_model_aliases(
    tx: &mut Transaction<'_, Postgres>,
    rows: &[Value],
) -> Result<usize, GatewayError> {
    for row in rows {
        sqlx::query(
            r#"
            INSERT INTO gateway_model_aliases
            SELECT * FROM jsonb_populate_record(NULL::gateway_model_aliases, $1)
            ON CONFLICT (id) DO UPDATE SET
              upstream_model = EXCLUDED.upstream_model,
              priority = EXCLUDED.priority,
              weight = EXCLUDED.weight,
              enabled = EXCLUDED.enabled,
              updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(sqlx::types::Json(row))
        .execute(&mut **tx)
        .await
        .map_err(map_db_error)?;
    }
    Ok(rows.len())
}
