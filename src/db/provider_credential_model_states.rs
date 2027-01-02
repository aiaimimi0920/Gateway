use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use time::OffsetDateTime;

use crate::error::{sanitize_provider_error_message, GatewayError};
use crate::provider_failure::ProviderFailureClassification;
use crate::provider_health_state::{
    candidate_penalty_status, transition_for_failure_with_retry_after,
};
use crate::routing::candidate::RouteCandidate;

use super::{format_timestamp, map_db_error};

pub(crate) mod control;
pub mod recovery;

#[derive(Debug, Clone)]
pub struct RecordCredentialModelFailureInput {
    pub provider_account_id: String,
    pub provider_credential_id: Option<String>,
    pub provider_credential_ref: Option<String>,
    pub protocol_profile: Option<String>,
    pub model: String,
    pub upstream_status: Option<u16>,
    pub upstream_retry_after_ms: Option<u64>,
    pub error_message: Option<String>,
    pub classification: ProviderFailureClassification,
}

#[derive(Debug, Clone)]
pub struct RecordCredentialModelSuccessInput {
    pub provider_account_id: String,
    pub provider_credential_id: Option<String>,
    pub provider_credential_ref: Option<String>,
    pub protocol_profile: Option<String>,
    pub model: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialModelStateFilters {
    pub provider_account_id: Option<String>,
    pub provider_credential_id: Option<String>,
    pub provider_credential_ref: Option<String>,
    pub protocol_profile: Option<String>,
    pub model: Option<String>,
    pub status: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayProviderCredentialModelStateView {
    pub id: String,
    pub provider_account_id: String,
    pub provider_credential_id: Option<String>,
    pub provider_credential_ref: Option<String>,
    pub protocol_profile: Option<String>,
    pub model: String,
    pub status: String,
    pub failure_class: Option<String>,
    pub failure_scope: Option<String>,
    pub failure_count: i32,
    pub last_error: Option<String>,
    pub last_upstream_status: Option<i32>,
    pub cooldown_until: Option<String>,
    pub last_success_at: Option<String>,
    pub last_failure_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, FromRow)]
struct GatewayProviderCredentialModelStateRow {
    id: String,
    provider_account_id: String,
    provider_credential_id: Option<String>,
    provider_credential_ref: Option<String>,
    protocol_profile: Option<String>,
    model: String,
    status: String,
    failure_class: Option<String>,
    failure_scope: Option<String>,
    failure_count: i32,
    last_error: Option<String>,
    last_upstream_status: Option<i32>,
    cooldown_until: Option<OffsetDateTime>,
    last_success_at: Option<OffsetDateTime>,
    last_failure_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

enum WriteTarget<'a> {
    Pool(&'a PgPool),
    Locked(&'a mut sqlx::PgConnection),
}

pub async fn record_provider_credential_model_failure(
    pool: &PgPool,
    input: RecordCredentialModelFailureInput,
) -> Result<Option<GatewayProviderCredentialModelStateView>, GatewayError> {
    write_failure(WriteTarget::Pool(pool), input, true).await
}

async fn write_failure(
    executor: WriteTarget<'_>,
    input: RecordCredentialModelFailureInput,
    overwrite: bool,
) -> Result<Option<GatewayProviderCredentialModelStateView>, GatewayError> {
    let transition = transition_for_failure_with_retry_after(
        &input.classification,
        input.upstream_retry_after_ms,
    );
    if !transition.penalizes_candidate {
        return Ok(None);
    }
    let identity = RecordCredentialModelSuccessInput {
        provider_account_id: input.provider_account_id,
        provider_credential_id: input.provider_credential_id,
        provider_credential_ref: input.provider_credential_ref,
        protocol_profile: input.protocol_profile,
        model: input.model,
    };
    write_observation(
        executor,
        identity,
        transition,
        input
            .error_message
            .as_deref()
            .map(durable_model_error_message),
        input.upstream_status.map(i32::from),
        overwrite,
    )
    .await
}

pub async fn record_provider_credential_model_success(
    pool: &PgPool,
    input: RecordCredentialModelSuccessInput,
) -> Result<GatewayProviderCredentialModelStateView, GatewayError> {
    write_success(WriteTarget::Pool(pool), input, true)
        .await?
        .ok_or_else(|| GatewayError::server_error("Credential model success was not persisted"))
}

async fn write_success(
    executor: WriteTarget<'_>,
    input: RecordCredentialModelSuccessInput,
    overwrite: bool,
) -> Result<Option<GatewayProviderCredentialModelStateView>, GatewayError> {
    write_observation(
        executor,
        input,
        crate::provider_health_state::transition_for_success(),
        None,
        None,
        overwrite,
    )
    .await
}

// Two unique constraints protect the same logical row. On concurrent first
// use, ON CONFLICT (id) can still fail on the independent identity constraint.
// Update hot rows in one statement. A lost insert may update only the same ID,
// and only for unconditional writers. An absent-row CAS must never overwrite
// the winner. No inference, quota change or committed counter is replayed.
async fn write_observation(
    executor: WriteTarget<'_>,
    identity: RecordCredentialModelSuccessInput,
    transition: crate::provider_health_state::CredentialModelHealthTransition,
    error: Option<String>,
    upstream_status: Option<i32>,
    overwrite: bool,
) -> Result<Option<GatewayProviderCredentialModelStateView>, GatewayError> {
    let mut owned;
    let db = match executor {
        WriteTarget::Pool(pool) => {
            owned = pool.acquire().await.map_err(map_db_error)?;
            &mut *owned
        }
        WriteTarget::Locked(connection) => connection,
    };
    let id = provider_credential_model_state_id(
        &identity.provider_account_id,
        identity.provider_credential_id.as_deref(),
        identity.provider_credential_ref.as_deref(),
        identity.protocol_profile.as_deref(),
        &identity.model,
    );
    let now = OffsetDateTime::now_utc();
    let cooldown = transition.cooldown_until(now);
    let failed = transition.penalizes_candidate;
    let update = || {
        sqlx::query_as::<_, GatewayProviderCredentialModelStateRow>(
            r#"
            update gateway_provider_credential_model_states set
              status = $2, failure_class = $3, failure_scope = $4,
              failure_count = case when $5 then failure_count + 1 else 0 end,
              last_error = $6, last_upstream_status = $7, cooldown_until = $8,
              last_success_at = case when $5 then last_success_at else $9 end,
              last_failure_at = case when $5 then $9 else last_failure_at end,
              updated_at = $9
            where id = $1 returning *
            "#,
        )
        .bind(&id)
        .bind(transition.status.as_str())
        .bind(&transition.failure_class)
        .bind(&transition.failure_scope)
        .bind(failed)
        .bind(&error)
        .bind(upstream_status)
        .bind(cooldown)
        .bind(now)
    };
    if overwrite {
        if let Some(row) = update()
            .fetch_optional(&mut *db)
            .await
            .map_err(map_db_error)?
        {
            return Ok(Some(to_view(row)));
        }
    }

    let row = sqlx::query_as::<_, GatewayProviderCredentialModelStateRow>(
        r#"
        insert into gateway_provider_credential_model_states (
          id, provider_account_id, provider_credential_id, provider_credential_ref, protocol_profile, model,
          status, failure_class, failure_scope, failure_count, last_error, last_upstream_status,
          cooldown_until, last_success_at, last_failure_at, created_at, updated_at
        ) values (
          $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $16
        )
        on conflict do nothing returning *
        "#,
    )
    .bind(&id)
    .bind(identity.provider_account_id)
    .bind(identity.provider_credential_id)
    .bind(identity.provider_credential_ref)
    .bind(identity.protocol_profile)
    .bind(identity.model)
    .bind(transition.status.as_str())
    .bind(&transition.failure_class)
    .bind(&transition.failure_scope)
    .bind(i32::from(failed))
    .bind(&error)
    .bind(upstream_status)
    .bind(cooldown)
    .bind((!failed).then_some(now))
    .bind(failed.then_some(now))
    .bind(now)
    .fetch_optional(&mut *db)
    .await
    .map_err(map_db_error)?;
    if row.is_some() || !overwrite {
        return Ok(row.map(to_view));
    }
    let row = update()
        .fetch_optional(&mut *db)
        .await
        .map_err(map_db_error)?
        .ok_or_else(|| {
            GatewayError::conflict("Credential model identity changed during creation")
        })?;
    Ok(Some(to_view(row)))
}

pub async fn list_provider_credential_model_states(
    pool: &PgPool,
    filters: CredentialModelStateFilters,
) -> Result<Vec<GatewayProviderCredentialModelStateView>, GatewayError> {
    let mut builder = QueryBuilder::<Postgres>::new(
        "select * from gateway_provider_credential_model_states where 1 = 1",
    );

    push_optional_text_filter(
        &mut builder,
        "provider_account_id",
        filters.provider_account_id.as_deref(),
    );
    push_optional_text_filter(
        &mut builder,
        "provider_credential_id",
        filters.provider_credential_id.as_deref(),
    );
    push_optional_text_filter(
        &mut builder,
        "provider_credential_ref",
        filters.provider_credential_ref.as_deref(),
    );
    push_optional_text_filter(
        &mut builder,
        "protocol_profile",
        filters.protocol_profile.as_deref(),
    );
    push_optional_text_filter(&mut builder, "model", filters.model.as_deref());
    push_optional_text_filter(&mut builder, "status", filters.status.as_deref());

    builder.push(" order by updated_at desc limit ");
    builder.push_bind(i64::try_from(filters.limit.unwrap_or(200).clamp(1, 1000)).unwrap_or(200));

    let rows = builder
        .build_query_as::<GatewayProviderCredentialModelStateRow>()
        .fetch_all(pool)
        .await
        .map_err(map_db_error)?;

    Ok(rows.into_iter().map(to_view).collect())
}

pub async fn apply_provider_credential_model_states_to_candidates(
    pool: &PgPool,
    candidates: &mut [RouteCandidate],
) -> Result<(), GatewayError> {
    let ids: Vec<_> = candidates
        .iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            let model = candidate
                .upstream_model
                .as_deref()
                .or(candidate.model_alias.as_deref())?;
            let id = provider_credential_model_state_id(
                &candidate.provider_account_id,
                candidate.provider_credential_id.as_deref(),
                candidate
                    .payload
                    .credential_id
                    .as_deref()
                    .or(candidate.provider_credential_id.as_deref()),
                Some(candidate.protocol_profile.as_str()),
                model,
            );
            Some((index, id))
        })
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let states = sqlx::query_as::<_, CandidateModelStateRow>(
        r#"
            select id, status, failure_count, cooldown_until
            from gateway_provider_credential_model_states
            where id = ANY($1)
            "#,
    )
    .bind(ids.iter().map(|(_, id)| id.as_str()).collect::<Vec<_>>())
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;
    let by_id: std::collections::HashMap<_, _> = states.iter().map(|s| (&s.id, s)).collect();
    for (index, id) in ids {
        let Some(state) = by_id.get(&id) else {
            continue;
        };
        let candidate = &mut candidates[index];

        if let Some(cooldown_until) = state.cooldown_until.map(format_timestamp) {
            if matches!(state.status.as_str(), "cooling" | "blocked") {
                candidate.cooldown_until = Some(cooldown_until.clone());
            }
            if let Some(reason) =
                candidate_penalty_status(state.status.as_str(), Some(cooldown_until.as_str()))
            {
                candidate.routing_degradation_reasons.push(reason);
            }
        } else if state.status == "blocked" {
            candidate.cooldown_until = Some("9999-12-31T23:59:59Z".to_string());
            candidate
                .routing_degradation_reasons
                .push("credential_model_blocked".to_string());
        } else if let Some(reason) = candidate_penalty_status(state.status.as_str(), None) {
            candidate.routing_degradation_reasons.push(reason);
        }
        candidate.failure_count = candidate
            .failure_count
            .saturating_add(u32::try_from(state.failure_count.max(0)).unwrap_or(0));
    }
    Ok(())
}

pub fn provider_credential_model_state_id(
    provider_account_id: &str,
    provider_credential_id: Option<&str>,
    provider_credential_ref: Option<&str>,
    protocol_profile: Option<&str>,
    model: &str,
) -> String {
    let mut hasher = Sha256::new();
    // Route-config credentials have a reference even when no database ID exists.
    let credential_key = provider_credential_id
        .or(provider_credential_ref)
        .unwrap_or("");
    for part in [
        provider_account_id,
        credential_key,
        protocol_profile.unwrap_or(""),
        model,
    ] {
        hasher.update(part.as_bytes());
        hasher.update([0x1f]);
    }
    format!("pcms_{}", hex::encode(hasher.finalize()))
}

#[derive(Debug, Clone, FromRow)]
struct CandidateModelStateRow {
    id: String,
    status: String,
    failure_count: i32,
    cooldown_until: Option<OffsetDateTime>,
}

fn push_optional_text_filter(
    builder: &mut QueryBuilder<Postgres>,
    column_name: &'static str,
    value: Option<&str>,
) {
    let Some(value) = value.and_then(trim_nonempty) else {
        return;
    };
    builder.push(" and ");
    builder.push(column_name);
    builder.push(" = ");
    builder.push_bind(value.to_string());
}

fn trim_nonempty(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn truncate_error(value: &str) -> String {
    value.chars().take(1000).collect()
}

pub(crate) fn durable_model_error_message(value: &str) -> String {
    truncate_error(&sanitize_provider_error_message(value))
}

fn to_view(row: GatewayProviderCredentialModelStateRow) -> GatewayProviderCredentialModelStateView {
    GatewayProviderCredentialModelStateView {
        id: row.id,
        provider_account_id: row.provider_account_id,
        provider_credential_id: row.provider_credential_id,
        provider_credential_ref: row.provider_credential_ref,
        protocol_profile: row.protocol_profile,
        model: row.model,
        status: row.status,
        failure_class: row.failure_class,
        failure_scope: row.failure_scope,
        failure_count: row.failure_count,
        last_error: row.last_error,
        last_upstream_status: row.last_upstream_status,
        cooldown_until: row.cooldown_until.map(format_timestamp),
        last_success_at: row.last_success_at.map(format_timestamp),
        last_failure_at: row.last_failure_at.map(format_timestamp),
        created_at: format_timestamp(row.created_at),
        updated_at: format_timestamp(row.updated_at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durable_model_error_message_redacts_before_truncating() {
        let raw = format!(
            "invalid api key; Authorization: Bearer model-state-secret; token=model-token-secret {}",
            "x".repeat(2_000)
        );

        let sanitized = durable_model_error_message(&raw);

        assert!(sanitized.contains("invalid api key"));
        assert!(sanitized.contains("[REDACTED]"));
        assert!(!sanitized.contains("model-state-secret"));
        assert!(!sanitized.contains("model-token-secret"));
        assert!(sanitized.chars().count() <= 1_000);
    }
}
