//! Route-document compilation into PostgreSQL provider account, credential, and capability payloads.

use crate::error::GatewayError;
use crate::protocol::registry::{
    ANTHROPIC_MESSAGES_FAMILY, BEDROCK_CONVERSE_FAMILY, COHERE_CHAT_FAMILY,
    GEMINI_GENERATE_CONTENT_FAMILY, OPENAI_CHAT_FAMILY, OPENAI_RESPONSES_FAMILY, SEARCH_API_FAMILY,
};
use crate::routing::candidate::{canonicalize_adapter_name, ProviderExecutionMode};
use crate::routing::config::{
    compile_route_document, effective_credential_id, CompiledCredential, CompiledProvider,
    ProviderConfigYaml, ProviderCredentialYaml, RouteConfigYaml,
};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct ProjectedProvider {
    pub route_provider_id: String,
    pub label: String,
    pub service_provider_key: Option<String>,
    pub service_provider_label: Option<String>,
    pub adapter: String,
    pub protocol_family: String,
    pub protocol_profile: String,
    pub status: String,
    pub execution_mode: ProviderExecutionMode,
    pub endpoint_execution_modes: Option<Value>,
    pub account_payload: Value,
    pub base_url: String,
    pub uses_default_account: bool,
    pub credentials: Vec<ProjectedCredential>,
    pub capabilities: Vec<ProjectedCapability>,
}

#[derive(Debug, Clone)]
pub struct ProjectedCredential {
    pub route_credential_id: String,
    pub label: String,
    pub status: String,
    pub stable_identity_key: Option<String>,
    pub static_fingerprint: Option<String>,
    pub auth_material_digest: String,
    pub token_expires_at: Option<time::OffsetDateTime>,
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectedCapability {
    pub model_code: String,
    pub endpoint_kind: String,
    pub upstream_model: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ProjectedAlias {
    pub alias: String,
    pub route_provider_id: String,
    pub upstream_model: Option<String>,
    pub priority: i32,
}

pub struct CompiledProjection {
    pub providers: Vec<ProjectedProvider>,
    pub aliases: Vec<ProjectedAlias>,
}

pub fn compile_projection(document: &RouteConfigYaml) -> Result<CompiledProjection, GatewayError> {
    let compiled = compile_route_document(document.clone()).map_err(|error| {
        GatewayError::bad_request(format!("Failed to compile route document for PG: {error}"))
            .with_code("console_route_compilation_failed")
    })?;
    let raw_by_id: BTreeMap<&str, &ProviderConfigYaml> = document
        .providers
        .iter()
        .map(|provider| (provider.id.as_str(), provider))
        .collect();

    let mut route_models_by_provider: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut disabled_route_models_by_provider: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for route in &document.model_routes {
        if route.pattern.contains('*') {
            continue;
        }
        let target_map = if route.enabled {
            &mut route_models_by_provider
        } else {
            &mut disabled_route_models_by_provider
        };
        for provider_id in &route.provider_ids {
            target_map
                .entry(provider_id.as_str())
                .or_default()
                .insert(route.pattern.clone());
        }
    }

    let mut providers = Vec::with_capacity(compiled.providers.len());
    for cp in &compiled.providers {
        let Some(raw) = raw_by_id.get(cp.id.as_str()).copied() else {
            continue;
        };
        providers.push(build_projected_provider(
            raw,
            cp,
            route_models_by_provider.get(cp.id.as_str()),
            disabled_route_models_by_provider.get(cp.id.as_str()),
        )?);
    }

    let mut aliases = Vec::new();
    for (alias, target) in &document.aliases {
        for provider in &providers {
            if provider.capabilities.iter().any(|cap| {
                cap.model_code == *target || cap.upstream_model.as_deref() == Some(target.as_str())
            }) {
                aliases.push(ProjectedAlias {
                    alias: alias.clone(),
                    route_provider_id: provider.route_provider_id.clone(),
                    upstream_model: Some(target.clone()),
                    priority: 100,
                });
            }
        }
    }

    Ok(CompiledProjection { providers, aliases })
}

fn build_projected_provider(
    raw: &ProviderConfigYaml,
    compiled: &CompiledProvider,
    explicit_route_models: Option<&BTreeSet<String>>,
    disabled_route_models: Option<&BTreeSet<String>>,
) -> Result<ProjectedProvider, GatewayError> {
    let adapter = canonicalize_adapter_name(&compiled.payload.adapter);
    let execution_mode = compiled
        .payload
        .execution_mode
        .unwrap_or(ProviderExecutionMode::DirectHttp);
    let endpoint_execution_modes = compiled
        .payload
        .endpoint_execution_modes
        .as_ref()
        .and_then(|modes| serde_json::to_value(modes).ok());

    let mut account_payload = serde_json::to_value(&compiled.payload).map_err(|error| {
        GatewayError::server_error(format!("serialize provider payload '{}': {error}", raw.id))
    })?;
    if let Some(obj) = account_payload.as_object_mut() {
        obj.insert("adapter".into(), Value::String(adapter.clone()));
        if let Some(preset) = &raw.preset {
            obj.insert("preset".into(), Value::String(preset.clone()));
        }
        if !compiled.supported_models.is_empty() {
            obj.insert(
                "supported_models".into(),
                serde_json::to_value(&compiled.supported_models).unwrap_or(Value::Null),
            );
        }
        if !raw.model_map.is_empty() {
            obj.insert(
                "model_map".into(),
                serde_json::to_value(&raw.model_map).unwrap_or(Value::Null),
            );
        }
        if !raw.credentials.is_empty() {
            // Credential pools own their own secrets; avoid stale provider-level secret bleed.
            obj.insert("api_key".into(), Value::String(String::new()));
            obj.remove("auth_token");
            obj.remove("credential_id");
            obj.remove("expires_at");
        }
    }

    let mut credentials = Vec::new();
    for (idx, (raw_cred, compiled_cred)) in raw
        .credentials
        .iter()
        .zip(compiled.credential_pool.iter())
        .enumerate()
    {
        let route_cred_id = effective_credential_id(&raw.id, idx, raw_cred).into_owned();
        credentials.push(build_projected_credential(
            raw,
            compiled,
            raw_cred,
            compiled_cred,
            route_cred_id,
        )?);
    }

    let any_enabled = if raw.credentials.is_empty() {
        !raw.explicit_credentials_only
    } else {
        credentials.iter().any(|c| c.status == "active")
    };
    let status = if any_enabled { "active" } else { "disabled" }.to_string();

    let capabilities =
        derive_capabilities(raw, compiled, explicit_route_models, disabled_route_models);

    Ok(ProjectedProvider {
        route_provider_id: raw.id.clone(),
        label: compiled.label.clone(),
        service_provider_key: raw.vendor_key.clone(),
        service_provider_label: raw.vendor_name.clone(),
        adapter,
        protocol_family: compiled.protocol_family.clone(),
        protocol_profile: compiled.protocol_profile.clone(),
        status,
        execution_mode,
        endpoint_execution_modes,
        account_payload,
        base_url: compiled.payload.base_url.clone(),
        uses_default_account: raw.uses_provider_default_account(),
        credentials,
        capabilities,
    })
}

fn build_projected_credential(
    raw_provider: &ProviderConfigYaml,
    compiled_provider: &CompiledProvider,
    raw_cred: &ProviderCredentialYaml,
    compiled_cred: &CompiledCredential,
    route_cred_id: String,
) -> Result<ProjectedCredential, GatewayError> {
    let mut payload = serde_json::to_value(&compiled_cred.payload).map_err(|error| {
        GatewayError::server_error(format!(
            "serialize credential payload '{route_cred_id}': {error}"
        ))
    })?;
    if let Some(obj) = payload.as_object_mut() {
        insert_opt_str(obj, "refresh_token", raw_cred.refresh_token.as_deref());
        insert_opt_str(
            obj,
            "refresh_endpoint",
            raw_cred.refresh_endpoint.as_deref(),
        );
        insert_opt_str(
            obj,
            "refresh_client_id",
            raw_cred.refresh_client_id.as_deref(),
        );
        if let Some(secs) = raw_cred.token_expires_in_secs {
            obj.insert("token_expires_in_secs".into(), Value::from(secs));
        }
        insert_opt_str(obj, "expires_at", raw_cred.expires_at.as_deref());
        insert_opt_str(obj, "account_name", raw_cred.account_name.as_deref());
        insert_opt_str(obj, "accio_sgcookie", raw_cred.accio_sgcookie.as_deref());
        insert_opt_json(obj, "codex_catalog", &raw_cred.codex_catalog);
        insert_opt_json(obj, "model_catalog", &raw_cred.model_catalog);
        insert_opt_json(obj, "discovery", &raw_cred.discovery);
        insert_opt_json(obj, "grok_oauth", &raw_cred.grok_oauth);
        insert_opt_json(obj, "luma_oauth", &raw_cred.luma_oauth);
        insert_opt_json(obj, "kiro_oauth", &raw_cred.kiro_oauth);
        insert_opt_json(obj, "quick_oauth", &raw_cred.quick_oauth);
        insert_opt_json(obj, "vertex_oauth", &raw_cred.vertex_oauth);
        insert_opt_json(obj, "dim_oauth", &raw_cred.dim_oauth);
        insert_opt_json(obj, "nous_portal", &raw_cred.nous_portal);
        insert_opt_json(obj, "lobsterai", &raw_cred.lobsterai);
        insert_opt_json(obj, "dim_catalog", &raw_cred.dim_catalog);
        insert_opt_json(obj, "freebuff_session", &raw_cred.freebuff_session);
        if let Some(limit) = raw_cred.max_concurrent_requests {
            obj.insert("max_concurrent_requests".into(), Value::from(limit));
        }
        // Populate effective supported_models so route_filter never mistakes default_model
        // for a single-model allow-list.
        let effective_models = if !compiled_cred.supported_models.is_empty()
            || compiled_cred.explicit_model_selection
        {
            &compiled_cred.supported_models
        } else {
            &compiled_provider.supported_models
        };
        if compiled_cred.explicit_model_selection {
            obj.insert("explicit_model_selection".into(), Value::Bool(true));
        }
        if !effective_models.is_empty() || compiled_cred.explicit_model_selection {
            obj.insert(
                "supported_models".into(),
                serde_json::to_value(effective_models).unwrap_or(Value::Null),
            );
        } else {
            obj.remove("default_model");
            obj.remove("defaultModel");
        }
        if let Some(preset) = &raw_provider.preset {
            obj.insert("preset".into(), Value::String(preset.clone()));
        }
    }

    let stable_identity_key = super::identity::yaml_credential_stable_identity(raw_cred);
    let effective_base = raw_cred
        .base_url
        .as_deref()
        .unwrap_or(&compiled_provider.payload.base_url);
    let static_fingerprint = if stable_identity_key.is_none() {
        super::identity::static_key_fingerprint(Some(effective_base), raw_cred.api_key.as_deref())
    } else {
        None
    };
    let auth_material_digest = super::identity::yaml_auth_material_digest(raw_cred);
    let token_expires_at = super::identity::extract_effective_expiry(
        raw_cred.expires_at.as_deref(),
        raw_cred.api_key.as_deref(),
    );
    let label = raw_cred
        .account_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&route_cred_id)
        .chars()
        .take(160)
        .collect();
    let status = if compiled_cred.enabled {
        "active"
    } else {
        "disabled"
    }
    .to_string();

    Ok(ProjectedCredential {
        route_credential_id: route_cred_id,
        label,
        status,
        stable_identity_key,
        static_fingerprint,
        auth_material_digest,
        token_expires_at,
        payload,
    })
}

fn derive_capabilities(
    raw: &ProviderConfigYaml,
    compiled: &CompiledProvider,
    explicit_route_models: Option<&BTreeSet<String>>,
    disabled_route_models: Option<&BTreeSet<String>>,
) -> Vec<ProjectedCapability> {
    let mut models = BTreeSet::<String>::new();
    for model in &compiled.supported_models {
        if !model.trim().is_empty() {
            models.insert(model.trim().to_string());
        }
    }
    for cred in &compiled.credential_pool {
        for model in &cred.supported_models {
            if !model.trim().is_empty() {
                models.insert(model.trim().to_string());
            }
        }
    }
    for key in raw.model_map.keys() {
        if !key.trim().is_empty() {
            models.insert(key.trim().to_string());
        }
    }
    if let Some(route_models) = explicit_route_models {
        for model in route_models {
            models.insert(model.clone());
        }
    }
    if let Some(disabled) = disabled_route_models {
        for model in disabled {
            models.remove(model);
        }
    }

    let endpoint_kinds = derive_endpoint_kinds(raw, compiled);
    let mut capabilities = BTreeSet::new();
    for model_code in models {
        let upstream_model = raw.model_map.get(&model_code).cloned();
        for endpoint_kind in &endpoint_kinds {
            if matches!(*endpoint_kind, "search" | "fetch") {
                let operation = upstream_model
                    .as_deref()
                    .unwrap_or(&model_code)
                    .rsplit('-')
                    .next();
                if matches!(operation, Some("search" | "fetch" | "research" | "balance"))
                    && operation != Some(*endpoint_kind)
                {
                    continue;
                }
            }
            capabilities.insert(ProjectedCapability {
                model_code: model_code.clone(),
                endpoint_kind: endpoint_kind.to_string(),
                upstream_model: upstream_model.clone(),
            });
        }
    }
    capabilities.into_iter().collect()
}

fn derive_endpoint_kinds(
    raw: &ProviderConfigYaml,
    compiled: &CompiledProvider,
) -> Vec<&'static str> {
    if crate::protocol::registry::is_search_protocol_family(&compiled.protocol_family) {
        // Vendor-specific search families must keep the existing (model, endpoint)
        // keys used by access bundles, not fall through to chat completions.
        // Legacy generic search accounts can omit paths and use runtime defaults.
        if compiled.protocol_family == SEARCH_API_FAMILY
            && compiled.payload.search_path.is_none()
            && compiled.payload.fetch_path.is_none()
        {
            return vec!["search", "fetch"];
        }
        let mut endpoints = Vec::new();
        if compiled.payload.search_path.is_some() {
            endpoints.push("search");
        }
        if compiled.payload.fetch_path.is_some() {
            endpoints.push("fetch");
        }
        return endpoints;
    }
    let mut kinds = BTreeSet::new();
    let discovered: Vec<crate::provider_discovery::DiscoveredProtocol> = compiled
        .credential_pool
        .iter()
        .flat_map(|c| c.payload.discovered_protocols.iter())
        .chain(compiled.payload.discovered_protocols.iter())
        .map(|proto| proto.protocol)
        .collect();

    if !discovered.is_empty() {
        for protocol in discovered {
            push_discovered_protocol_endpoints(&mut kinds, protocol);
        }
    } else {
        push_family_endpoints(&mut kinds, &compiled.protocol_family);
        if compiled.payload.responses_path.is_some()
            || raw.preset.as_deref() == Some("chatgpt-codex-oauth-official-api")
            || raw.preset.as_deref() == Some("codex")
        {
            kinds.insert("responses");
        }
        if compiled.protocol_family == OPENAI_CHAT_FAMILY
            && raw.preset.as_deref() != Some("chatgpt-codex-oauth-official-api")
        {
            kinds.insert("chat_completions");
            kinds.insert("responses");
        }
    }
    if kinds.is_empty() {
        kinds.insert("chat_completions");
    }
    kinds.into_iter().collect()
}

fn push_discovered_protocol_endpoints(
    kinds: &mut BTreeSet<&'static str>,
    protocol: crate::provider_discovery::DiscoveredProtocol,
) {
    use crate::provider_discovery::DiscoveredProtocol;
    match protocol {
        DiscoveredProtocol::Responses => {
            kinds.insert("responses");
        }
        DiscoveredProtocol::ChatCompletions
        | DiscoveredProtocol::GeminiGenerateContent
        | DiscoveredProtocol::GeminiInteractions
        | DiscoveredProtocol::OllamaChat
        | DiscoveredProtocol::OllamaGenerate
        | DiscoveredProtocol::CohereChat
        | DiscoveredProtocol::DashscopeText
        | DiscoveredProtocol::DashscopeMultimodal => {
            kinds.insert("chat_completions");
        }
        DiscoveredProtocol::Messages => {
            kinds.insert("messages");
        }
        DiscoveredProtocol::BedrockConverse => {
            kinds.insert("chat_completions");
            kinds.insert("messages");
        }
        DiscoveredProtocol::Completions => {
            kinds.insert("completions");
        }
    }
}

fn push_family_endpoints(kinds: &mut BTreeSet<&'static str>, family: &str) {
    match family {
        OPENAI_RESPONSES_FAMILY => {
            kinds.insert("responses");
        }
        OPENAI_CHAT_FAMILY => {
            kinds.insert("chat_completions");
        }
        ANTHROPIC_MESSAGES_FAMILY => {
            kinds.insert("messages");
        }
        GEMINI_GENERATE_CONTENT_FAMILY => {
            kinds.insert("chat_completions");
        }
        BEDROCK_CONVERSE_FAMILY => {
            kinds.insert("chat_completions");
            kinds.insert("messages");
        }
        COHERE_CHAT_FAMILY | "dashscope_text" | "dashscope_multimodal" => {
            kinds.insert("chat_completions");
        }
        _ => {
            kinds.insert("chat_completions");
        }
    }
}

fn insert_opt_str(obj: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(val) = value.map(str::trim).filter(|v| !v.is_empty()) {
        obj.insert(key.into(), Value::String(val.to_string()));
    }
}

fn insert_opt_json<T: serde::Serialize>(
    obj: &mut Map<String, Value>,
    key: &str,
    value: &Option<T>,
) {
    if let Some(val) = value {
        if let Ok(encoded) = serde_json::to_value(val) {
            obj.insert(key.into(), encoded);
        }
    }
}
