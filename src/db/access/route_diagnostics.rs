//! Non-secret stage-by-stage diagnostics for PostgreSQL access-key route resolution.

use super::*;
use crate::routing::config::RejectedCandidate;

#[derive(Debug, Clone, FromRow)]
pub(super) struct ProviderStatusDiagnosticRow {
    pub id: String,
    pub label: String,
    pub status: String,
    pub cooldown_until: Option<OffsetDateTime>,
    pub archived_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, FromRow)]
pub(super) struct CredentialStatusDiagnosticRow {
    pub id: String,
    pub provider_account_id: String,
    pub label: String,
    pub status: String,
    pub cooldown_until: Option<OffsetDateTime>,
    pub archived_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
    pub payload_inline: Option<Json<Value>>,
}

pub(super) async fn load_provider_status_diagnostics(
    pool: &PgPool,
    provider_account_ids: &[String],
) -> Result<HashMap<String, ProviderStatusDiagnosticRow>, GatewayError> {
    if provider_account_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query_as::<_, ProviderStatusDiagnosticRow>(
        r#"
        SELECT id, label, status, cooldown_until, archived_at
        FROM gateway_provider_accounts
        WHERE id = ANY($1)
        "#,
    )
    .bind(provider_account_ids)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;
    Ok(rows.into_iter().map(|r| (r.id.clone(), r)).collect())
}

pub(super) async fn load_credential_status_diagnostics(
    pool: &PgPool,
    provider_account_ids: &[String],
) -> Result<HashMap<String, Vec<CredentialStatusDiagnosticRow>>, GatewayError> {
    if provider_account_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query_as::<_, CredentialStatusDiagnosticRow>(
        r#"
        SELECT id, provider_account_id, label, status, cooldown_until, archived_at, last_error, payload_inline
        FROM gateway_provider_credentials
        WHERE provider_account_id = ANY($1)
        ORDER BY created_at ASC
        "#,
    )
    .bind(provider_account_ids)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;
    let mut map: HashMap<String, Vec<CredentialStatusDiagnosticRow>> = HashMap::new();
    for row in rows {
        map.entry(row.provider_account_id.clone())
            .or_default()
            .push(row);
    }
    Ok(map)
}

pub(super) fn classify_inactive_credential(
    row: &CredentialStatusDiagnosticRow,
    now: OffsetDateTime,
) -> &'static str {
    if row.archived_at.is_some() || row.status == "disabled" {
        return "account_disabled";
    }
    if crate::server_storage::identity::pg_last_error_is_auth_failure(row.last_error.as_deref()) {
        return "credential_token_expired";
    }
    if let Some(payload) = row.payload_inline.as_ref().map(|j| &j.0) {
        if crate::server_storage::identity::pg_payload_expiry(payload).is_some_and(|exp| exp <= now)
        {
            return "credential_token_expired";
        }
    }
    if row.status == "cooling" || row.cooldown_until.is_some_and(|until| until > now) {
        return "credential_cooling";
    }
    "credential_inactive"
}

pub(super) fn record_rejection(out: &mut Vec<RejectedCandidate>, rejection: RejectedCandidate) {
    if out.len() >= 100 {
        return;
    }
    if !out.iter().any(|prev| {
        prev.provider_account_id == rejection.provider_account_id
            && prev.real_credential_ref == rejection.real_credential_ref
            && prev.stage == rejection.stage
            && prev.reason == rejection.reason
    }) {
        out.push(rejection);
    }
}

pub(super) async fn diagnose_empty_projection_rows(
    pool: &PgPool,
    access_key: &AccessKeyAuthRecord,
    projection: &CachedAccessProjection,
    requested_model: &str,
) -> Result<(bool, bool, Vec<String>), GatewayError> {
    let other_endpoint_authorized = projection
        .rows_by_model
        .get(requested_model)
        .is_some_and(|rows| !rows.is_empty());

    let active_bundle_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM gateway_access_key_bundle_bindings kb
        JOIN gateway_access_bundles b ON b.id = kb.bundle_id
        WHERE kb.access_key_id = $1
          AND b.status = 'active'
          AND (b.project_id = $2 OR b.project_id IS NULL)
        "#,
    )
    .bind(&access_key.id)
    .bind(&access_key.resolved_project_id)
    .fetch_one(pool)
    .await
    .map_err(map_db_error)?;
    let key_has_active_bundles = active_bundle_count > 0;

    // Detect if a provider bound to this key's bundles has the requested model disabled/unsynced in catalog.
    let unsynced_providers: Vec<String> = if key_has_active_bundles {
        sqlx::query_scalar(
            r#"
            SELECT DISTINCT pc.provider_account_id
            FROM gateway_access_key_bundle_bindings kb
            JOIN gateway_access_bundles b ON b.id = kb.bundle_id
              AND b.status = 'active'
              AND (b.project_id = $2 OR b.project_id IS NULL)
            JOIN gateway_access_bundle_items bi ON bi.bundle_id = b.id
            JOIN gateway_platform_access_catalog pac ON pac.id = bi.platform_access_id
            JOIN gateway_provider_capability_catalog pc ON pc.id = pac.provider_capability_id
            WHERE kb.access_key_id = $1
              AND pac.model_code = $3
              AND (pac.status <> 'active' OR pac.enabled_for_sale = false OR pc.enabled = false)
            ORDER BY pc.provider_account_id ASC
            LIMIT 20
            "#,
        )
        .bind(&access_key.id)
        .bind(&access_key.resolved_project_id)
        .bind(requested_model)
        .fetch_all(pool)
        .await
        .map_err(map_db_error)?
    } else {
        Vec::new()
    };

    Ok((
        key_has_active_bundles,
        other_endpoint_authorized,
        unsynced_providers,
    ))
}
