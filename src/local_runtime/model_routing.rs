//! Use persistent local model health when ranking route candidates.
use super::LocalRuntime;
use crate::db::{GatewayProviderCredentialModelStateView, RecordCredentialModelSuccessInput};
use crate::provider_health_state::candidate_penalty_status;
use crate::{error::GatewayError, routing::candidate::RouteCandidate};

impl LocalRuntime {
    pub async fn apply_model_states(
        &self,
        candidates: &mut [RouteCandidate],
    ) -> Result<(), GatewayError> {
        if candidates.is_empty() {
            return Ok(());
        }
        let mut tx = self.read_pool.begin().await.map_err(super::storage_error)?;
        let mut resolved_accounts: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        let mut state_ids = Vec::with_capacity(candidates.len());
        let mut candidate_slots = Vec::with_capacity(candidates.len());

        for candidate in candidates.iter() {
            let Some(model) = candidate
                .upstream_model
                .as_deref()
                .or(candidate.model_alias.as_deref())
            else {
                candidate_slots.push(None);
                continue;
            };
            let canonical_account = if let Some(existing) =
                resolved_accounts.get(&candidate.provider_account_id)
            {
                existing.clone()
            } else {
                let resolved =
                    super::model_identity::resolve(&mut tx, &candidate.provider_account_id).await?;
                resolved_accounts.insert(candidate.provider_account_id.clone(), resolved.clone());
                resolved
            };
            let state_id = RecordCredentialModelSuccessInput {
                provider_account_id: canonical_account,
                provider_credential_id: candidate.provider_credential_id.clone(),
                provider_credential_ref: candidate
                    .payload
                    .credential_id
                    .clone()
                    .or_else(|| candidate.provider_credential_id.clone()),
                protocol_profile: Some(candidate.protocol_profile.clone()),
                model: model.to_owned(),
            }
            .state_id();
            candidate_slots.push(Some(state_id.clone()));
            state_ids.push(state_id);
        }

        if state_ids.is_empty() {
            tx.commit().await.map_err(super::storage_error)?;
            return Ok(());
        }

        let mut builder = sqlx::QueryBuilder::new(
            "SELECT id, payload FROM credential_model_states WHERE id IN (",
        );
        let mut separated = builder.separated(", ");
        for id in &state_ids {
            separated.push_bind(id);
        }
        separated.push_unseparated(")");
        let rows: Vec<(String, String)> = builder
            .build_query_as()
            .fetch_all(&mut *tx)
            .await
            .map_err(super::storage_error)?;
        tx.commit().await.map_err(super::storage_error)?;

        if rows.is_empty() {
            return Ok(());
        }
        let payloads: std::collections::HashMap<String, String> = rows.into_iter().collect();

        for (candidate, slot) in candidates.iter_mut().zip(candidate_slots.into_iter()) {
            let Some(payload) = slot.and_then(|id| payloads.get(&id)) else {
                continue;
            };
            let state: GatewayProviderCredentialModelStateView = serde_json::from_str(payload)
                .map_err(|_| GatewayError::server_error("Local model state is corrupt"))?;
            if let Some(cooldown) = &state.cooldown_until {
                if matches!(state.status.as_str(), "cooling" | "blocked") {
                    candidate.cooldown_until = Some(cooldown.clone());
                }
            } else if state.status == "blocked" {
                candidate.cooldown_until = Some("9999-12-31T23:59:59Z".into());
            }
            if let Some(reason) =
                candidate_penalty_status(&state.status, state.cooldown_until.as_deref())
            {
                candidate.routing_degradation_reasons.push(reason);
            }
            candidate.failure_count = candidate
                .failure_count
                .saturating_add(state.failure_count.max(0) as u32);
        }
        Ok(())
    }
}
