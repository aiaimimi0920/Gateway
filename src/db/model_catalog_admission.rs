//! Request-local credential witnesses. Health never mutates the entitlement cache or selects a route.
use std::collections::HashMap;

use sqlx::PgPool;

use super::{
    list_active_provider_credentials_for_accounts, map_db_error, GatewayProviderCredentialView,
};
use crate::error::GatewayError;
use crate::protocol::chatgpt::codex_client::catalog::capabilities::{ASTRA, PUBLIC_ULTRAFAST};
use crate::routing::call_flow::PreparedRoutePayload;
use crate::routing::candidate::{ProviderExecutionMode, RouteCandidate};
use crate::routing::config::HostedAstra;

// Cheap prefilter only. Never grant capabilities without checking the prepared
// credential, the exact destination and the complete, account-bound snapshot.
pub(super) fn has_metadata(raw: &serde_json::Value, model: &str) -> bool {
    model == ASTRA
        || PUBLIC_ULTRAFAST.contains(&model)
        || ["codex_catalog", "codexCatalog"]
            .iter()
            .any(|k| raw[*k]["models"].get(model).is_some())
}

pub(super) fn record_astra(
    routes: &mut HostedAstra,
    model: &str,
    credential: &GatewayProviderCredentialView,
    prepared: Result<Option<PreparedRoutePayload>, GatewayError>,
    require_default_match: bool,
) {
    let mut route = match prepared {
        Ok(Some(route)) => route,
        Ok(None) => return,
        Err(_) => {
            tracing::warn!("skipping invalid hosted Codex credential in model metadata");
            return;
        }
    };
    if !route
        .supported_protocol_families
        .iter()
        .any(|f| f == crate::protocol::registry::OPENAI_RESPONSES_FAMILY)
        || (require_default_match
            && route
                .payload
                .default_model
                .as_deref()
                .is_some_and(|v| v != model))
    {
        return;
    }
    route.payload.credential_id = Some(credential.id.clone());
    routes.record(
        model,
        &credential.provider_account_id,
        &credential.id,
        &credential.payload,
        &route.payload,
    );
}

// Only a concrete, same-spelling Responses first hop can supply a declaration.
// Keep this request-local: the shared access projection contains no account material.
pub(super) fn astra_routes<'a>(
    model: Option<&str>,
    candidates: impl IntoIterator<Item = &'a RouteCandidate>,
    pools: &HashMap<String, Vec<GatewayProviderCredentialView>>,
) -> HostedAstra {
    let mut routes = HostedAstra::default();
    routes.database_routes = true;
    let Some(model) = model else {
        return routes;
    };
    let credentials: HashMap<_, _> = pools
        .values()
        .flatten()
        .map(|c| (c.id.as_str(), c))
        .collect();
    for c in candidates {
        if c.model_fallback_hop != 0
            || c.model_alias.as_deref() != Some(model)
            || c.upstream_model.as_deref().is_some_and(|m| m != model)
            || c.resolved_execution_mode != ProviderExecutionMode::DirectHttp
            || !c
                .supported_protocol_families
                .iter()
                .any(|f| f == crate::protocol::registry::OPENAI_RESPONSES_FAMILY)
        {
            continue;
        }
        if let Some(credential) = c
            .provider_credential_id
            .as_deref()
            .and_then(|id| credentials.get(id))
            .filter(|cred| cred.provider_account_id == c.provider_account_id)
            .filter(|cred| has_metadata(&cred.payload, model))
        {
            routes.record(
                model,
                &c.provider_account_id,
                &credential.id,
                &credential.payload,
                &c.payload,
            );
        }
    }
    routes
}

#[derive(Default)]
pub(super) struct CatalogCredentials {
    pools: HashMap<String, Vec<GatewayProviderCredentialView>>,
}

impl CatalogCredentials {
    pub(super) fn pool(&self, provider: &str) -> Option<&Vec<GatewayProviderCredentialView>> {
        self.pools.get(provider)
    }

    pub(super) async fn load(pool: &PgPool, providers: &[String]) -> Result<Self, GatewayError> {
        if providers.is_empty() {
            return Ok(Self::default());
        }
        // Even an archived/disabled pool must not silently become an account-only credential.
        let owners = sqlx::query_scalar::<_, String>(
            "select distinct provider_account_id from gateway_provider_credentials where provider_account_id = any($1)",
        )
        .bind(providers)
        .fetch_all(pool)
        .await
        .map_err(map_db_error)?;
        let mut pools = owners
            .into_iter()
            .map(|id| (id, Vec::new()))
            .collect::<HashMap<_, _>>();
        for credential in list_active_provider_credentials_for_accounts(pool, providers).await? {
            pools
                .entry(credential.provider_account_id.clone())
                .or_default()
                .push(credential);
        }
        Ok(Self { pools })
    }

    pub(super) fn allows(
        &self,
        provider: &str,
        upstream: &str,
        supports: impl Fn(&GatewayProviderCredentialView) -> bool,
        admit: &impl Fn(&str, Option<&str>, &str) -> bool,
    ) -> bool {
        match self.pools.get(provider) {
            Some(credentials) => credentials.iter().any(|credential| {
                supports(credential) && admit(provider, Some(&credential.id), upstream)
            }),
            None => admit(provider, None, upstream),
        }
    }
}

#[cfg(test)]
mod tests;
