//! OpenCode Console (`opencode-api`, pay-as-you-go) and OpenCode Go (`opencode-go-api`,
//! subscription) official API channels.
//!
//! Strictly separates the two billing products and routes Chat / Responses / Anthropic Messages /
//! Embeddings to their native Console endpoints. Every entrance (OpenCode CLI or Codex through
//! Gateway) is framed with the OpenCode CLI wire identity (`cli_identity`, `cli_transport`) using
//! the account's own key. Client-restricted free-tier chat models on the metered Console lane are
//! still rejected before send; no anonymous or free-tier gate markers are ever synthesized.

pub(crate) mod catalog;
pub(crate) mod chat;
pub(crate) mod cli_identity;
pub(crate) mod cli_transport;
pub(crate) mod free_tier;
pub(crate) mod headers;
pub(crate) mod messages;
pub(crate) mod responses;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(all(test, feature = "line-opencode-official-api"))]
mod tests;
pub(crate) mod usage;
#[cfg(all(test, feature = "line-opencode-official-api"))]
mod wire_tests;

pub use gateway_provider_kit::opencode::{
    valid_opencode_api_key as valid_key, valid_opencode_public_token, LINE_OPENCODE_OFFICIAL_API,
    OPENCODE_CONSOLE_DESCRIPTOR, OPENCODE_DESCRIPTORS, OPENCODE_FREE_DESCRIPTOR,
    OPENCODE_FREE_PRESET, OPENCODE_GO_BASE_URL as GO_BASE, OPENCODE_GO_DESCRIPTOR,
    OPENCODE_GO_MESSAGES_URL as GO_MESSAGES_URL, OPENCODE_GO_MODELS_URL as GO_SOURCE,
    OPENCODE_GO_PRESET as GO_PRESET, OPENCODE_GO_USAGE_URL as GO_USAGE_URL,
    OPENCODE_METERED_BASE_URL as METERED_BASE,
    OPENCODE_METERED_MESSAGES_URL as METERED_MESSAGES_URL,
    OPENCODE_METERED_MODELS_URL as METERED_SOURCE, OPENCODE_METERED_PRESET as METERED_PRESET,
};

use crate::protocol::{
    call_flow::*,
    canonical::{CanonicalRelayRequest, EndpointKind},
};
use crate::{
    error::{FallbackHint, GatewayError},
    routing::candidate::{ProviderAccountPayload, ProviderExecutionMode, RouteCandidate},
    upstream::common::RequestPlan,
};
use std::collections::HashMap;

/// 免费层允许空 key 或 `public` 匿名令牌；付费层必须是正式 key。
fn key_ok(product: Product, key: &str) -> bool {
    match product {
        Product::Free => valid_opencode_public_token(key),
        Product::Metered | Product::Go => valid_key(key),
    }
}

pub const METERED_PROFILE: &str = "opencode";
pub const GO_PROFILE: &str = "opencode_go";
pub const METERED_AUTH_MODE: &str = "opencode_api_key";
pub const GO_AUTH_MODE: &str = "opencode_go_api_key";
/// 免费层（anonymous public tier）profile / auth mode / preset。
pub const FREE_PROFILE: &str = "opencode_free";
pub const FREE_AUTH_MODE: &str = "opencode_public";
pub const FREE_PRESET: &str = OPENCODE_FREE_PRESET;
pub const ANTHROPIC_VERSION: &str = "2023-06-01";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Metered,
    Go,
    /// 免费层（anonymous public tier）：无需 API key，`Authorization: Bearer public`。
    Free,
}

impl Product {
    pub const fn preset(self) -> &'static str {
        match self {
            Self::Metered => METERED_PRESET,
            Self::Go => GO_PRESET,
            Self::Free => FREE_PRESET,
        }
    }

    pub const fn profile(self) -> &'static str {
        match self {
            Self::Metered => METERED_PROFILE,
            Self::Go => GO_PROFILE,
            Self::Free => FREE_PROFILE,
        }
    }

    pub const fn auth_mode(self) -> &'static str {
        match self {
            Self::Metered => METERED_AUTH_MODE,
            Self::Go => GO_AUTH_MODE,
            Self::Free => FREE_AUTH_MODE,
        }
    }

    pub const fn base_url(self) -> &'static str {
        match self {
            Self::Metered => METERED_BASE,
            Self::Go => GO_BASE,
            Self::Free => METERED_BASE,
        }
    }

    pub const fn messages_url(self) -> &'static str {
        match self {
            Self::Metered => METERED_MESSAGES_URL,
            Self::Go => GO_MESSAGES_URL,
            Self::Free => METERED_MESSAGES_URL,
        }
    }

    pub const fn catalog_source(self) -> &'static str {
        match self {
            Self::Metered => METERED_SOURCE,
            Self::Go => GO_SOURCE,
            Self::Free => METERED_SOURCE,
        }
    }
}

pub fn product_for_preset(preset: Option<&str>) -> Option<Product> {
    match preset? {
        METERED_PRESET => Some(Product::Metered),
        GO_PRESET => Some(Product::Go),
        FREE_PRESET => Some(Product::Free),
        _ => None,
    }
}

pub fn product_for_auth_mode(mode: Option<&str>) -> Option<Product> {
    match mode? {
        METERED_AUTH_MODE => Some(Product::Metered),
        GO_AUTH_MODE => Some(Product::Go),
        FREE_AUTH_MODE => Some(Product::Free),
        _ => None,
    }
}

pub fn product_for_base_url(base_url: &str) -> Option<Product> {
    match base_url.trim().trim_end_matches('/') {
        METERED_BASE => Some(Product::Metered),
        GO_BASE => Some(Product::Go),
        _ => None,
    }
}

pub fn product(payload: &ProviderAccountPayload) -> Option<Product> {
    product_for_auth_mode(payload.auth_mode.as_deref())
}

pub fn owns_payload(payload: &ProviderAccountPayload) -> bool {
    product(payload).is_some()
}

pub fn has_go_plan(candidates: &[RouteCandidate]) -> bool {
    candidates
        .iter()
        .any(|c| product(&c.payload) == Some(Product::Go))
}

pub fn not_metered(candidate: &RouteCandidate) -> bool {
    product(&candidate.payload) != Some(Product::Metered)
}

pub(crate) fn abort_bad_request(code: &'static str, message: impl Into<String>) -> GatewayError {
    let message = message.into();
    let mut error = GatewayError::bad_request(message.clone()).with_code(code);
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort { reason: message };
    error
}

pub(crate) fn invalid() -> GatewayError {
    abort_bad_request(
        "invalid_opencode_api",
        "Invalid OpenCode Console/Go configuration, oc_sk_/sk- API key, or unsupported endpoint.",
    )
}

pub fn validate(payload: &ProviderAccountPayload, adapter: &str) -> Result<(), GatewayError> {
    let Some(prod) = product(payload) else {
        return Ok(());
    };
    crate::implementation_lines::ensure_payload_compiled(payload)?;
    let descriptor = match prod {
        Product::Metered => &OPENCODE_CONSOLE_DESCRIPTOR,
        Product::Go => &OPENCODE_GO_DESCRIPTOR,
        Product::Free => &OPENCODE_FREE_DESCRIPTOR,
    };
    if descriptor.validate_base_url(&payload.base_url).is_err()
        || adapter != "openai_compatible"
        || payload.adapter != adapter
        // Provider-level payloads of explicit-credential pools carry no key; every send is
        // still re-checked by `validate_plan`, which requires the product's key format.
        || (!payload.api_key.is_empty() && !key_ok(prod, &payload.api_key))
        || payload.auth_header_name.is_some()
        || payload.auth_token.is_some()
        || payload.session_auth.is_some()
        || payload.keepalive.is_some()
        || !payload.headers.is_empty()
        || payload.extra_body.as_ref().is_some_and(|v| !v.is_empty())
        || !payload.discovered_protocols.is_empty()
        || payload
            .execution_mode
            .is_some_and(|m| m != ProviderExecutionMode::DirectHttp)
        || payload
            .endpoint_execution_modes
            .as_ref()
            .is_some_and(|m| m.values().any(|v| *v != ProviderExecutionMode::DirectHttp))
        || !matches!(
            payload.request_client_profile,
            None | Some(crate::protocol::request_profile::RequestClientProfile::Auto)
        )
        || payload.call_flow.is_some_and(|f| {
            !matches!(f.call_adapter, CallAdapter::Auto | CallAdapter::Openai)
                || f.fingerprint_adapter != FingerprintAdapter::Auto
                || !matches!(
                    f.special_adapter,
                    SpecialAdapter::Auto | SpecialAdapter::None
                )
        })
        || payload
            .chat_completions_path
            .as_deref()
            .is_some_and(|p| p != "/chat/completions")
        || payload
            .embeddings_path
            .as_deref()
            .is_some_and(|p| p != "/embeddings")
        || [
            &payload.responses_path,
            &payload.messages_path,
            &payload.completions_path,
            &payload.audio_transcriptions_path,
            &payload.audio_speech_path,
            &payload.search_path,
            &payload.fetch_path,
            &payload.research_path,
            &payload.balance_path,
        ]
        .iter()
        .any(|p| p.is_some())
    {
        return Err(invalid());
    }
    Ok(())
}

pub(crate) fn validate_declaration(
    cfg: &crate::routing::config::ProviderConfigYaml,
) -> anyhow::Result<()> {
    let declared_preset = product_for_preset(cfg.preset.as_deref());
    let declared_auth = product_for_auth_mode(cfg.auth_mode.as_deref());
    let cred_auth = cfg
        .credentials
        .iter()
        .find_map(|c| product_for_auth_mode(c.auth_mode.as_deref()));
    let Some(prod) = declared_preset.or(declared_auth).or(cred_auth) else {
        return Ok(());
    };
    anyhow::ensure!(
        declared_preset.is_none_or(|p| p == prod)
            && declared_auth.is_none_or(|p| p == prod)
            && cfg.base_url.trim().trim_end_matches('/') == prod.base_url()
            && cfg.headers.is_empty()
            && cfg.extra_body.is_empty()
            && cfg.credentials.iter().all(|c| {
                c.refresh_token.is_none()
                    && c.discovery.is_none()
                    && c.discovery_job.is_none()
                    && c.headers.is_empty()
                    && c.extra_body.is_empty()
                    && c.auth_mode.as_deref().is_none_or(|m| m == prod.auth_mode())
                    && c.api_key.as_deref().is_none_or(|k| key_ok(prod, k))
                    && c.base_url
                        .as_deref()
                        .is_none_or(|b| b.trim().trim_end_matches('/') == prod.base_url())
            }),
        "OpenCode product preset, oc_sk_/sk- key format, and official endpoint cannot be mixed or overridden."
    );
    Ok(())
}

pub fn validate_request(
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
) -> Result<(), GatewayError> {
    let Some(prod) = product(payload) else {
        return Ok(());
    };
    if !matches!(
        req.endpoint_kind,
        EndpointKind::ChatCompletions
            | EndpointKind::Responses
            | EndpointKind::Messages
            | EndpointKind::Embeddings
    ) || req.previous_response_id.is_some()
        || req
            .raw_body
            .get("conversation")
            .is_some_and(|v| !v.is_null())
        || req.raw_body.get("store").is_some_and(|v| v == true)
        || req.raw_body.get("background").is_some_and(|v| v == true)
        || req.tools.iter().any(|tool| tool.tool_type != "function")
    {
        return Err(invalid());
    }
    if let Some(model) = req.requested_model.as_deref() {
        catalog::ensure_model_callable(prod, model)?;
    }
    Ok(())
}

pub fn validate_plan(
    payload: &ProviderAccountPayload,
    plan: &RequestPlan,
) -> Result<(), GatewayError> {
    let Some(prod) = product(payload) else {
        return Ok(());
    };
    validate(payload, payload.canonical_adapter())?;
    let body = plan.body.as_ref().ok_or_else(invalid)?;
    let expected_url_ok = match plan.response_kind {
        EndpointKind::ChatCompletions => {
            plan.url.strip_prefix(prod.base_url()) == Some("/chat/completions")
        }
        EndpointKind::Responses => plan.url.strip_prefix(prod.base_url()) == Some("/responses"),
        EndpointKind::Embeddings => plan.url.strip_prefix(prod.base_url()) == Some("/embeddings"),
        EndpointKind::Messages => plan.url == prod.messages_url(),
        _ => false,
    };
    let Some(model) = body["model"]
        .as_str()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    else {
        return Err(invalid());
    };
    catalog::ensure_model_callable(prod, model)?;
    if !expected_url_ok
        || plan.method != rquest::Method::POST
        || !plan.query.is_empty()
        || !key_ok(prod, &payload.api_key)
    {
        return Err(invalid());
    }
    Ok(())
}

pub(crate) fn families() -> Vec<String> {
    use crate::protocol::registry::*;
    vec![
        OPENAI_CHAT_FAMILY.into(),
        OPENAI_RESPONSES_FAMILY.into(),
        ANTHROPIC_MESSAGES_FAMILY.into(),
        OPENAI_EMBEDDINGS_FAMILY.into(),
    ]
}

pub(crate) fn native_selected(payload: &ProviderAccountPayload, endpoint: EndpointKind) -> bool {
    owns_payload(payload)
        && matches!(
            endpoint,
            EndpointKind::ChatCompletions | EndpointKind::Messages | EndpointKind::Responses
        )
}

pub(crate) async fn execute_native(
    client: &crate::upstream::client::UpstreamClient,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
    extra_headers: Option<&HashMap<String, String>>,
) -> Result<serde_json::Value, GatewayError> {
    let prod = product(payload).ok_or_else(invalid)?;
    let plan = match req.endpoint_kind {
        EndpointKind::ChatCompletions => {
            crate::upstream::client::UpstreamClient::build_request_plan(payload, req, model, false)?
        }
        EndpointKind::Messages => messages::plan(payload, req, model, false)?,
        EndpointKind::Responses => responses::plan(payload, req, model, false)?,
        _ => return Err(invalid()),
    };
    let mut pending = client.send_profiled_plan_with_context(
        payload,
        &plan,
        rquest::header::HeaderMap::new(),
        extra_headers,
    )?;
    let renames = pending.take_opencode_renames();
    let response = pending
        .send()
        .await
        .map_err(|_| response_error().with_code("opencode_transport_failed"))?;
    if !response.status().is_success() {
        return Err(crate::upstream::response_error::classify_response_error(
            response,
            prod.profile(),
            "OpenCode native inference HTTP error",
        )
        .await);
    }
    let wire = match req.endpoint_kind {
        EndpointKind::ChatCompletions => free_tier::Wire::Chat,
        EndpointKind::Messages => free_tier::Wire::Messages,
        EndpointKind::Responses => free_tier::Wire::Responses,
        _ => unreachable!("OpenCode native plan accepts only Chat, Messages, and Responses"),
    };
    let body = restore_free_tier(
        match req.endpoint_kind {
            EndpointKind::ChatCompletions => chat::read_native(response).await,
            EndpointKind::Messages => messages::read(response).await,
            EndpointKind::Responses => responses::read(response).await,
            _ => unreachable!("OpenCode native plan accepts only Chat, Messages, and Responses"),
        },
        wire,
        renames,
    );
    body
}

/// 已解析 JSON 响应的别名还原；无映射时原样返回。
pub(crate) fn restore_free_tier_value(
    mut body: serde_json::Value,
    wire: free_tier::Wire,
    renames: Option<(free_tier::Wire, free_tier::ToolRenames)>,
) -> serde_json::Value {
    if let Some((_, table)) = renames {
        free_tier::aliases::restore_json(wire, &table, &mut body);
    }
    body
}

/// 免费层响应里工具名是 `mcp_*` 别名；在交给调用方前还原成原名。
pub(crate) fn restore_free_tier(
    body: Result<serde_json::Value, GatewayError>,
    wire: free_tier::Wire,
    renames: Option<(free_tier::Wire, free_tier::ToolRenames)>,
) -> Result<serde_json::Value, GatewayError> {
    body.map(|body| restore_free_tier_value(body, wire, renames))
}

/// 通用 buffered 路径的还原：在规范响应的工具名位置上换回原名。
pub(crate) fn restore_free_tier_canonical(
    mut response: crate::protocol::canonical::CanonicalRelayResponse,
    wire: free_tier::Wire,
    renames: Option<(free_tier::Wire, free_tier::ToolRenames)>,
) -> crate::protocol::canonical::CanonicalRelayResponse {
    let Some((_, table)) = renames else {
        return response;
    };
    for call in &mut response.tool_calls {
        if let Some(name) = call.name.take() {
            call.name = Some(table.resolve(&name).unwrap_or(&name).to_owned());
        }
    }
    let mut value = serde_json::to_value(&response).unwrap_or(serde_json::Value::Null);
    if free_tier::aliases::restore_json(wire, &table, &mut value) {
        if let Ok(restored) = serde_json::from_value(value) {
            response = restored;
        }
    }
    response
}

pub(crate) async fn read_response(
    response: rquest::Response,
) -> Result<crate::protocol::canonical::CanonicalRelayResponse, GatewayError> {
    chat::read_canonical(response).await
}

pub(crate) fn response_error() -> GatewayError {
    let mut error =
        GatewayError::server_error("OpenCode returned a failed or invalid inference response.")
            .with_code("opencode_response_failed");
    error.http_status = Some(502);
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: "OpenCode response received; do not replay inference.".into(),
    };
    error
}

pub(crate) fn stream_error() -> crate::protocol::stream_error::ProtocolStreamError {
    crate::protocol::stream_error::ProtocolStreamError::classified(
        "invalid_opencode_stream: incomplete or invalid Chat stream",
        response_error(),
    )
}
