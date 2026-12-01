//! Official Together AI API Key boundary (`together-openai`), distinct from generic compatible relays.

pub const PRESET: &str = "together-openai";
pub const BASE: &str = "https://api.together.ai/v1";
pub const ALT_BASE: &str = "https://api.together.xyz/v1";
pub const SOURCE: &str = "https://api.together.ai/v1/models";
pub const ALT_SOURCE: &str = "https://api.together.xyz/v1/models";
const CATALOG_KEY: &str = "gateway_together_catalog";

pub fn is_catalog_source(source: &str) -> bool {
    matches!(source, SOURCE | ALT_SOURCE)
}

pub fn is_official_base_url(raw: &str) -> bool {
    let trimmed = raw.trim().trim_end_matches('/');
    if !matches!(trimmed, BASE | ALT_BASE) {
        return false;
    }
    url::Url::parse(trimmed).is_ok_and(|url| {
        url.scheme() == "https"
            && matches!(url.host_str(), Some("api.together.xyz" | "api.together.ai"))
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
    })
}

pub fn owns_payload(payload: &crate::routing::candidate::ProviderAccountPayload) -> bool {
    payload.adapter.trim() == "openai_compatible" && is_official_base_url(&payload.base_url)
}

pub fn validate(
    preset: Option<&str>,
    payload: &crate::routing::candidate::ProviderAccountPayload,
) -> anyhow::Result<()> {
    if preset == Some(PRESET) || owns_payload(payload) {
        anyhow::ensure!(
            owns_payload(payload)
                // Older hosted accounts omit auth_mode; the OpenAI sender defaults to Bearer.
                && matches!(payload.auth_mode.as_deref(), None | Some("bearer"))
                && payload.chat_completions_path.as_deref() == Some("/chat/completions")
                && payload.responses_path.is_none()
                && payload.completions_path.is_none()
                && payload.embeddings_path.is_none()
                && payload.audio_transcriptions_path.is_none()
                && payload.audio_speech_path.is_none()
                && payload.messages_path.is_none()
                && payload.search_path.is_none()
                && payload.fetch_path.is_none()
                && payload.research_path.is_none()
                && payload.balance_path.is_none()
                && payload.auth_header_name.is_none()
                && payload.auth_token.is_none()
                && payload.session_auth.is_none(),
            "Together AI requires an official v1 endpoint (https://api.together.ai/v1 or https://api.together.xyz/v1) and Bearer API Key."
        );
        anyhow::ensure!(
            payload.headers.is_empty()
                && valid_catalog_extra_body(payload)
                && payload.discovered_protocols.is_empty()
                && payload.keepalive.is_none()
                && payload
                    .execution_mode
                    .is_none_or(|mode| mode == crate::routing::candidate::ProviderExecutionMode::DirectHttp)
                && payload.endpoint_execution_modes.as_ref().is_none_or(|m| {
                    m.values().all(|mode| {
                        *mode == crate::routing::candidate::ProviderExecutionMode::DirectHttp
                    })
                })
                && matches!(
                    payload.request_client_profile,
                    None | Some(crate::protocol::request_profile::RequestClientProfile::Auto)
                )
                && payload.call_flow.is_none_or(|flow| {
                    matches!(
                        flow.call_adapter,
                        crate::protocol::call_flow::CallAdapter::Auto
                            | crate::protocol::call_flow::CallAdapter::Openai
                    ) && flow.fingerprint_adapter
                        == crate::protocol::call_flow::FingerprintAdapter::Auto
                        && matches!(
                            flow.special_adapter,
                            crate::protocol::call_flow::SpecialAdapter::Auto
                                | crate::protocol::call_flow::SpecialAdapter::None
                        )
                }),
            "Together AI does not allow custom headers, body overrides, browser execution, or alternate call paths."
        );
    }
    Ok(())
}

fn valid_catalog_extra_body(payload: &crate::routing::candidate::ProviderAccountPayload) -> bool {
    let Some(extra) = payload.extra_body.as_ref() else {
        return true;
    };
    if extra.len() != 1 {
        return false;
    }
    let Some(value) = extra.get(CATALOG_KEY) else {
        return false;
    };
    let Ok(catalog) = serde_json::from_value::<
        crate::provider_discovery::model_catalog::ModelCatalog,
    >(value.clone()) else {
        return false;
    };
    catalog.validate(Some(PRESET), &payload.base_url).is_ok()
}

pub fn is_reserved_extra_key(key: &str) -> bool {
    key == CATALOG_KEY
}

pub fn configure(
    payload: &mut crate::routing::candidate::ProviderAccountPayload,
    catalog: &crate::provider_discovery::model_catalog::ModelCatalog,
) {
    if owns_payload(payload)
        && !catalog.supported_endpoints.is_empty()
        && payload
            .extra_body
            .as_ref()
            .is_none_or(std::collections::HashMap::is_empty)
    {
        payload.extra_body = Some(
            [(
                CATALOG_KEY.to_string(),
                serde_json::to_value(catalog).expect("catalog serializes"),
            )]
            .into(),
        );
    }
}

/// Restore a directory snapshot from hosted payload storage before route policy is applied.
pub(crate) fn hydrate(
    payload: &mut crate::routing::candidate::ProviderAccountPayload,
    raw: Option<&serde_json::Value>,
) -> Result<(), crate::error::GatewayError> {
    let Some(raw) = raw else { return Ok(()) };
    if !owns_payload(payload) {
        return Ok(());
    }
    #[derive(serde::Deserialize)]
    struct Input {
        #[serde(default, alias = "modelCatalog")]
        model_catalog: Option<crate::provider_discovery::model_catalog::ModelCatalog>,
    }
    let input: Input = serde_json::from_value(raw.clone()).map_err(|_| invalid_payload())?;
    let Some(catalog) = input.model_catalog else {
        return Ok(());
    };
    if raw.get("extra_body").is_some_and(|value| {
        !value.is_null() && value.as_object().is_none_or(|object| !object.is_empty())
    }) {
        return Err(invalid_payload());
    }
    catalog
        .validate(Some(PRESET), &payload.base_url)
        .map_err(|_| invalid_payload())?;
    configure(payload, &catalog);
    Ok(())
}

fn invalid_payload() -> crate::error::GatewayError {
    crate::error::GatewayError::bad_request("Invalid Together AI provider payload.")
}

pub fn families(
    payload: &crate::routing::candidate::ProviderAccountPayload,
    model: Option<&str>,
) -> Option<Vec<String>> {
    if !owns_payload(payload) {
        return None;
    }
    let extra = payload.extra_body.as_ref()?;
    let catalog = serde_json::from_value::<crate::provider_discovery::model_catalog::ModelCatalog>(
        extra.get(CATALOG_KEY)?.clone(),
    )
    .ok()?;
    let routes = catalog.supported_endpoints.get(model?)?;
    let mut families = Vec::new();
    for route in routes {
        let family = match route.as_str() {
            "/chat/completions" => crate::protocol::registry::OPENAI_CHAT_FAMILY,
            "/completions" => crate::protocol::registry::OPENAI_LEGACY_COMPLETIONS_FAMILY,
            "/responses" => crate::protocol::registry::OPENAI_RESPONSES_FAMILY,
            _ => continue,
        };
        if !families.iter().any(|existing| existing == family) {
            families.push(family.to_string());
        }
    }
    Some(families)
}

/// Together `/v1/models` returns a top-level JSON array `[...]`, while compatible fixtures may wrap `{"data":[...]}`.
pub fn extract_catalog_items(body: &serde_json::Value) -> Option<&[serde_json::Value]> {
    body.as_array()
        .or_else(|| body.get("data").and_then(serde_json::Value::as_array))
        .map(Vec::as_slice)
        .filter(|items| !items.is_empty() && items.len() <= 2048)
}

/// Keep serverless text models; embeddings require a dedicated inference endpoint, not this preset.
pub fn catalog_accepts_item(item: &serde_json::Value) -> bool {
    match item.get("type").and_then(serde_json::Value::as_str) {
        Some(kind) => matches!(
            kind.trim().to_ascii_lowercase().as_str(),
            "chat" | "language" | "code"
        ),
        None => false,
    }
}

pub fn catalog_routes(item: &serde_json::Value) -> Vec<String> {
    match item
        .get("type")
        .and_then(serde_json::Value::as_str)
        .map(|kind| kind.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("chat" | "language" | "code") => vec![
            "/chat/completions".to_string(),
            "/completions".to_string(),
            "/responses".to_string(),
        ],
        _ => Vec::new(),
    }
}

pub fn validate_catalog(
    catalog: &crate::provider_discovery::model_catalog::ModelCatalog,
    preset: Option<&str>,
) -> anyhow::Result<()> {
    if catalog.supported_endpoints.is_empty() {
        return Ok(());
    }
    anyhow::ensure!(
        preset == Some(PRESET)
            && is_catalog_source(&catalog.source_url)
            && catalog.supported_endpoints.len() == catalog.models.len(),
        "Endpoint declarations must match the Together AI catalog."
    );
    for model in &catalog.models {
        let routes = catalog.supported_endpoints.get(model);
        anyhow::ensure!(
            routes.is_some_and(|routes| {
                if catalog.source_url == ALT_SOURCE && routes.as_slice() == ["/embeddings"] {
                    return true;
                }
                !routes.is_empty()
                    && routes.len() <= 3
                    && routes.iter().all(|route| {
                        matches!(
                            route.as_str(),
                            "/chat/completions" | "/completions" | "/responses"
                        )
                    })
                    && routes
                        .iter()
                        .collect::<std::collections::HashSet<_>>()
                        .len()
                        == routes.len()
            }),
            "Invalid Together AI model endpoint declarations."
        );
    }
    Ok(())
}
