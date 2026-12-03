//! Durable credential/model health with the shared server classification rules.
use super::{storage_error, LocalRuntime};
use crate::db::provider_credential_model_states::recovery::ModelHealthSnapshot;
use crate::db::provider_credential_model_states::{
    durable_model_error_message, provider_credential_model_state_id,
};
use crate::{
    db::*, error::GatewayError, provider_health_state::transition_for_failure_with_retry_after,
    state::AppState,
};
use sqlx::{QueryBuilder, Sqlite};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
mod control;
mod recovery;
#[cfg(test)]
mod recovery_tests;

static HEALTHY_MODEL_STATES: std::sync::LazyLock<dashmap::DashMap<(String, String), ()>> =
    std::sync::LazyLock::new(Default::default);
const MAX_HEALTHY_CACHE_ENTRIES: usize = 8_192;

pub(super) fn invalidate_owner_healthy_cache(owner: &str) {
    HEALTHY_MODEL_STATES.retain(|(entry_owner, _), _| entry_owner != owner);
}

fn mark_healthy_cached(owner: &str, state_id: String) {
    if HEALTHY_MODEL_STATES.len() >= MAX_HEALTHY_CACHE_ENTRIES {
        let victims: Vec<(String, String)> = HEALTHY_MODEL_STATES
            .iter()
            .take(64)
            .map(|entry| entry.key().clone())
            .collect();
        for victim in victims {
            HEALTHY_MODEL_STATES.remove(&victim);
        }
    }
    HEALTHY_MODEL_STATES.insert((owner.to_owned(), state_id), ());
}

impl LocalRuntime {
    pub async fn model_success(
        &self,
        input: RecordCredentialModelSuccessInput,
    ) -> Result<GatewayProviderCredentialModelStateView, GatewayError> {
        let row = self
            .update_model(input, None, None)
            .await?
            .ok_or_else(|| GatewayError::server_error("Model state was not persisted"))?;
        mark_healthy_cached(&self.owner, row.id.clone());
        Ok(row)
    }

    async fn record_model_success_if_needed(
        &self,
        input: RecordCredentialModelSuccessInput,
    ) -> Result<(), GatewayError> {
        let raw_id = input.state_id();
        if HEALTHY_MODEL_STATES.contains_key(&(self.owner.clone(), raw_id.clone())) {
            return Ok(());
        }
        {
            let mut conn = self.pool.acquire().await.map_err(storage_error)?;
            let canonical_account =
                super::model_identity::resolve(&mut conn, &input.provider_account_id).await?;
            let canonical_id = provider_credential_model_state_id(
                &canonical_account,
                input.provider_credential_id.as_deref(),
                input.provider_credential_ref.as_deref(),
                input.protocol_profile.as_deref(),
                &input.model,
            );
            let payload: Option<String> =
                sqlx::query_scalar("SELECT payload FROM credential_model_states WHERE id = ?")
                    .bind(&canonical_id)
                    .fetch_optional(&mut *conn)
                    .await
                    .map_err(storage_error)?;
            if let Some(raw) = payload {
                let row = decode(&raw)?;
                if row.status == "active" && row.failure_count == 0 && row.cooldown_until.is_none()
                {
                    mark_healthy_cached(&self.owner, raw_id);
                    if canonical_id != row.id {
                        mark_healthy_cached(&self.owner, canonical_id);
                    }
                    mark_healthy_cached(&self.owner, row.id);
                    return Ok(());
                }
            }
        }
        let row = self.model_success(input).await?;
        mark_healthy_cached(&self.owner, raw_id);
        mark_healthy_cached(&self.owner, row.id);
        Ok(())
    }

    pub async fn model_failure(
        &self,
        input: RecordCredentialModelFailureInput,
    ) -> Result<Option<GatewayProviderCredentialModelStateView>, GatewayError> {
        if !transition_for_failure_with_retry_after(
            &input.classification,
            input.upstream_retry_after_ms,
        )
        .penalizes_candidate
        {
            return Ok(None);
        }
        invalidate_owner_healthy_cache(&self.owner);
        let identity = RecordCredentialModelSuccessInput {
            provider_account_id: input.provider_account_id.clone(),
            provider_credential_id: input.provider_credential_id.clone(),
            provider_credential_ref: input.provider_credential_ref.clone(),
            protocol_profile: input.protocol_profile.clone(),
            model: input.model.clone(),
        };
        let result = self.update_model(identity, Some(input), None).await;
        invalidate_owner_healthy_cache(&self.owner);
        result
    }

    async fn update_model(
        &self,
        mut input: RecordCredentialModelSuccessInput,
        failure: Option<RecordCredentialModelFailureInput>,
        expected: Option<&ModelHealthSnapshot>,
    ) -> Result<Option<GatewayProviderCredentialModelStateView>, GatewayError> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage_error)?;
        // Resolve under the same writer transaction as the update. A request
        // selected before a rename must not recreate the retired identity.
        input.provider_account_id =
            super::model_identity::resolve(&mut tx, &input.provider_account_id).await?;
        let id = provider_credential_model_state_id(
            &input.provider_account_id,
            input.provider_credential_id.as_deref(),
            input.provider_credential_ref.as_deref(),
            input.protocol_profile.as_deref(),
            &input.model,
        );
        let payload: Option<String> =
            sqlx::query_scalar("SELECT payload FROM credential_model_states WHERE id = ?")
                .bind(&id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage_error)?;
        if expected.is_some_and(|expected| expected.version != payload) {
            return Ok(None);
        }
        // Advance even under clock rollback/equal timestamps; all owner writes change the CAS token.
        let previous = payload.as_deref().map(decode).transpose()?;
        let now = previous
            .as_ref()
            .map(|row| {
                OffsetDateTime::parse(&row.updated_at, &Rfc3339)
                    .map_err(|_| GatewayError::server_error("Local model timestamp is corrupt"))
            })
            .transpose()?
            .map(|time| {
                time.checked_add(time::Duration::nanoseconds(1))
                    .ok_or_else(|| {
                        GatewayError::server_error("Local model timestamp cannot advance")
                    })
            })
            .transpose()?
            .map_or_else(OffsetDateTime::now_utc, |previous| {
                previous.max(OffsetDateTime::now_utc())
            });
        let time = now
            .format(&Rfc3339)
            .map_err(|_| GatewayError::server_error("Local model timestamp cannot be formatted"))?;
        let mut row = if let Some(previous) = previous {
            previous
        } else {
            GatewayProviderCredentialModelStateView {
                id,
                provider_account_id: input.provider_account_id,
                provider_credential_id: input.provider_credential_id,
                provider_credential_ref: input.provider_credential_ref,
                protocol_profile: input.protocol_profile,
                model: input.model,
                status: "active".into(),
                failure_class: None,
                failure_scope: None,
                failure_count: 0,
                last_error: None,
                last_upstream_status: None,
                cooldown_until: None,
                last_success_at: None,
                last_failure_at: None,
                created_at: time.clone(),
                updated_at: time.clone(),
            }
        };
        row.updated_at = time.clone();
        if let Some(failure) = failure {
            let transition = transition_for_failure_with_retry_after(
                &failure.classification,
                failure.upstream_retry_after_ms,
            );
            row.status = transition.status.as_str().into();
            row.failure_class = transition.failure_class.clone();
            row.failure_scope = transition.failure_scope.clone();
            row.failure_count = row.failure_count.saturating_add(1);
            row.last_error = failure
                .error_message
                .as_deref()
                .map(durable_model_error_message);
            row.last_upstream_status = failure.upstream_status.map(i32::from);
            row.cooldown_until = transition
                .cooldown_until(now)
                .map(|time| time.format(&Rfc3339).expect("timestamp"));
            row.last_failure_at = Some(time.clone());
        } else {
            row.status = "active".into();
            row.failure_class = None;
            row.failure_scope = None;
            row.failure_count = 0;
            row.last_error = None;
            row.last_upstream_status = None;
            row.cooldown_until = None;
            row.last_success_at = Some(time.clone());
        }
        let payload = serde_json::to_string(&row)
            .map_err(|_| GatewayError::server_error("Cannot serialize model state"))?;
        sqlx::query(
            "INSERT INTO credential_model_states(id, payload, updated) VALUES (?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, updated = excluded.updated",
        )
        .bind(&row.id)
        .bind(payload)
        .bind(time)
        .execute(&mut *tx)
        .await
        .map_err(storage_error)?;
        tx.commit().await.map_err(storage_error)?;
        Ok(Some(row))
    }

    pub async fn list_model_states(
        &self,
        filters: CredentialModelStateFilters,
    ) -> Result<Vec<GatewayProviderCredentialModelStateView>, GatewayError> {
        let mut query =
            QueryBuilder::<Sqlite>::new("SELECT payload FROM credential_model_states WHERE 1 = 1");
        for (field, value) in [
            ("providerAccountId", filters.provider_account_id),
            ("providerCredentialId", filters.provider_credential_id),
            ("providerCredentialRef", filters.provider_credential_ref),
            ("protocolProfile", filters.protocol_profile),
            ("model", filters.model),
            ("status", filters.status),
        ] {
            if let Some(value) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                query
                    .push(" AND json_extract(payload, '$.")
                    .push(field)
                    .push("') = ");
                if field == "providerAccountId" {
                    query
                        .push("COALESCE((SELECT canonical FROM model_provider_aliases WHERE alias=")
                        .push_bind(value.to_string())
                        .push("),")
                        .push_bind(value.to_string())
                        .push(")");
                } else {
                    query.push_bind(value.to_string());
                }
            }
        }
        query
            .push(" ORDER BY updated DESC LIMIT ")
            .push_bind(filters.limit.unwrap_or(200).clamp(1, 1000) as i64);
        let rows: Vec<String> = query
            .build_query_scalar()
            .fetch_all(&self.read_pool)
            .await
            .map_err(storage_error)?;
        rows.iter().map(|payload| decode(payload)).collect()
    }
}

fn decode(payload: &str) -> Result<GatewayProviderCredentialModelStateView, GatewayError> {
    serde_json::from_str(payload)
        .map_err(|_| GatewayError::server_error("Local credential model state is corrupt"))
}

pub async fn success(
    state: &AppState,
    input: RecordCredentialModelSuccessInput,
) -> Result<(), GatewayError> {
    if let Some(local) = &state.local_runtime {
        local.record_model_success_if_needed(input).await?;
    } else if let Some(pool) = &state.pg_pool {
        record_provider_credential_model_success(pool, input).await?;
    }
    Ok(())
}
pub async fn failure(
    state: &AppState,
    input: RecordCredentialModelFailureInput,
) -> Result<(), GatewayError> {
    crate::routing::model_circuit::health_control::record_failure(state, input, None).await
}
