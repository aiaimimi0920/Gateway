use super::*;
use crate::protocol::chatgpt::codex_client::catalog::capabilities::ASTRA;
use crate::routing::config::HostedAstra;

pub async fn list_models_for_project(
    pool: &PgPool,
    project_id: &str,
) -> Result<Vec<ModelInfo>, GatewayError> {
    list_models_for_project_admitted(pool, project_id, &|_, _, _| true, None).await
}

pub(crate) async fn list_models_for_project_admitted(
    pool: &PgPool,
    project_id: &str,
    admit: &impl Fn(&str, Option<&str>, &str) -> bool,
    astra: Option<&mut HostedAstra>,
) -> Result<Vec<ModelInfo>, GatewayError> {
    let project = get_active_project(pool, project_id).await?;
    let route_policy = get_route_policy_for_models(
        pool,
        &project.id,
        project.default_route_policy_id.as_deref(),
    )
    .await?;
    let alias_rows = sqlx::query_as::<_, GatewayModelAliasRow>(
        r#"
        select id, project_id, scope_type, alias, provider_account_id, upstream_model, priority, weight, enabled, created_at, updated_at
        from gateway_model_aliases
        where project_id = $1 or project_id is null
        order by alias asc, priority asc, weight desc, created_at asc
        "#,
    )
    .bind(&project.id)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)?;

    let provider_rows = fetch_active_provider_rows(pool)
        .await?
        .into_iter()
        .filter(|provider| {
            provider_allowed_by_route_policy(
                provider,
                route_policy.as_ref().map(|policy| &policy.config),
            )
        })
        .collect::<Vec<_>>();
    let provider_account_ids = provider_rows
        .iter()
        .map(|row| row.id.clone())
        .collect::<Vec<_>>();
    let capability_rows = if provider_account_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as::<_, ProviderCapabilityModelRow>(
            r#"
            select
              provider_account_id,
              model_code,
              upstream_model
            from gateway_provider_capability_catalog
            where enabled = true
              and provider_account_id = any($1)
            group by provider_account_id, model_code, upstream_model
            order by provider_account_id asc, model_code asc
            "#,
        )
        .bind(&provider_account_ids)
        .fetch_all(pool)
        .await
        .map_err(map_db_error)?
    };
    let credentials =
        crate::db::model_catalog_admission::CatalogCredentials::load(pool, &provider_account_ids)
            .await?;
    let mut defaults = HashMap::new();
    let mut accounts = HashMap::new();
    let listed: HashSet<_> = capability_rows
        .iter()
        .filter(|r| r.model_code == ASTRA)
        .map(|r| r.provider_account_id.as_str())
        .chain(
            alias_rows
                .iter()
                .filter(|r| r.enabled && r.alias == ASTRA)
                .map(|r| r.provider_account_id.as_str()),
        )
        .collect();
    for provider_row in &provider_rows {
        if !provider_allowed_by_route_policy(
            provider_row,
            route_policy.as_ref().map(|policy| &policy.config),
        ) {
            continue;
        }
        let Some(account_payload) = provider_payload_value_from_row(provider_row).await? else {
            continue;
        };
        let Some(payload) = provider_payload_from_value(provider_row, &account_payload)? else {
            continue;
        };
        if astra.is_some()
            && credentials.pool(&provider_row.id).is_some()
            && (listed.contains(provider_row.id.as_str())
                || payload.default_model.as_deref() == Some(ASTRA))
        {
            accounts.insert(provider_row.id.as_str(), (provider_row, account_payload));
        }
        defaults.insert(provider_row.id.clone(), payload.default_model);
    }
    let entries = super::catalog_selection::visible_entries(
        route_policy.as_ref().map(|policy| &policy.config),
        &alias_rows,
        &provider_rows,
        &capability_rows,
        &defaults,
        &|provider, model, upstream| {
            credentials.allows(
                provider,
                upstream,
                |credential| {
                    credential_payload_supports_model(
                        &credential.payload,
                        Some(model),
                        Some(upstream),
                    )
                },
                admit,
            )
        },
    );
    if let Some(routes) = astra {
        let aliases = alias_rows
            .iter()
            .filter(|row| row.enabled && row.alias == ASTRA)
            .collect::<Vec<_>>();
        let providers = entries
            .iter()
            .filter(|(_, model, actual)| model == ASTRA && actual == ASTRA)
            .map(|(p, _, _)| p.as_str())
            .collect::<BTreeSet<_>>();
        for id in providers {
            let Some((row, account)) = accounts.get(id) else {
                continue;
            };
            // An explicit alias wins over project defaults; never use another account's default.
            let alias = aliases.iter().find(|a| {
                a.provider_account_id == id
                    && a.upstream_model.as_deref().is_none_or(|m| m == ASTRA)
            });
            if !aliases.is_empty() && alias.is_none() {
                continue;
            }
            let upstream = alias.and_then(|a| a.upstream_model.as_deref());
            for credential in credentials.pool(id).into_iter().flatten() {
                if credential_payload_supports_model(&credential.payload, Some(ASTRA), upstream)
                    && admit(id, Some(&credential.id), ASTRA)
                {
                    let prepared = providers::prepare_credential(
                        row,
                        account,
                        credential,
                        Some(ASTRA),
                        upstream,
                    );
                    crate::db::model_catalog_admission::record_astra(
                        routes,
                        credential,
                        prepared,
                        alias.is_none(),
                    );
                }
            }
        }
    }
    let model_ids = entries
        .into_iter()
        .map(|(_, id, _)| id)
        .collect::<BTreeSet<_>>();
    let created = OffsetDateTime::now_utc().unix_timestamp();
    Ok(model_ids
        .into_iter()
        .map(|id| ModelInfo {
            id,
            object: "model".to_string(),
            created,
            owned_by: "neuro-gateway".to_string(),
        })
        .collect())
}

pub(crate) struct PgGeminiModelCapabilities {
    by_model: HashMap<String, (bool, bool)>,
    wildcard_generate: bool,
    wildcard_count_tokens: bool,
}

impl PgGeminiModelCapabilities {
    pub(crate) fn methods_for(&self, model_id: &str) -> Vec<&'static str> {
        let (can_generate, can_count) = self
            .by_model
            .get(model_id)
            .copied()
            .unwrap_or((self.wildcard_generate, self.wildcard_count_tokens));
        let mut out = Vec::new();
        if can_generate {
            out.push("generateContent");
            out.push("streamGenerateContent");
        }
        if can_count {
            out.push("countTokens");
        }
        out
    }
}

pub(crate) async fn load_gemini_model_capabilities_for_pg(
    pool: &PgPool,
) -> Result<PgGeminiModelCapabilities, GatewayError> {
    let provider_rows = fetch_active_provider_rows(pool).await?;
    let mut provider_caps = HashMap::new();
    let mut wildcard_generate = false;
    let mut wildcard_count_tokens = false;

    for row in &provider_rows {
        let Some(account_payload) = provider_payload_value_from_row(row).await? else {
            continue;
        };
        let Some(payload) = provider_payload_from_value(row, account_payload)? else {
            continue;
        };
        let can_gen = crate::routing::protocol_resolution::payload_supports_gemini_generation(
            &payload,
            &row.protocol_family,
        );
        let can_count = crate::protocol::token_counting::gemini::supports_candidate(&payload);
        if payload.default_model.is_none() {
            wildcard_generate |= can_gen;
            wildcard_count_tokens |= can_count;
        }
        if let Some(default_model) = payload.default_model.as_deref() {
            provider_caps.insert(
                row.id.clone(),
                (can_gen, can_count, Some(default_model.to_string())),
            );
        } else {
            provider_caps.insert(row.id.clone(), (can_gen, can_count, None));
        }
    }

    let mut by_model: HashMap<String, (bool, bool)> = HashMap::new();
    for (can_gen, can_count, default_model) in provider_caps.values() {
        if let Some(model) = default_model {
            let entry = by_model.entry(model.clone()).or_insert((false, false));
            entry.0 |= *can_gen;
            entry.1 |= *can_count;
        }
    }

    let ids: Vec<String> = provider_caps.keys().cloned().collect();
    if !ids.is_empty() {
        let rows = sqlx::query_as::<_, ProviderCapabilityModelRow>(
            r#"
            select provider_account_id, model_code, upstream_model
            from gateway_provider_capability_catalog
            where enabled = true and provider_account_id = any($1)
            "#,
        )
        .bind(&ids)
        .fetch_all(pool)
        .await
        .map_err(map_db_error)?;
        for cap_row in rows {
            if let Some((can_gen, can_count, _)) = provider_caps.get(&cap_row.provider_account_id) {
                let entry = by_model.entry(cap_row.model_code).or_insert((false, false));
                entry.0 |= *can_gen;
                entry.1 |= *can_count;
            }
        }
    }

    Ok(PgGeminiModelCapabilities {
        by_model,
        wildcard_generate,
        wildcard_count_tokens,
    })
}
