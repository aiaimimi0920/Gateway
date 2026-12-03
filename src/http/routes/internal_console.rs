//! Console wire types, shared request/response boundaries and Gemini session route wiring.

mod chatgpt_catalog;
#[cfg(feature = "copilot-sdk-runtime")]
mod copilot_catalog;
#[cfg(feature = "copilot-sdk-runtime")]
pub(crate) use copilot_catalog::mount as mount_copilot_catalog;
mod cloudflare_catalog;
pub use cloudflare_catalog::read_cloudflare_model_catalog;
mod amd_radeon_usage;
mod nvidia_catalog;
mod opencode;
pub(crate) use opencode::mount as mount_opencode;
mod qwen_catalog;
pub use amd_radeon_usage::read_amd_radeon_usage;
pub use nvidia_catalog::{
    read_agnes_model_catalog, read_amd_radeon_model_catalog, read_anthropic_model_catalog,
    read_cohere_model_catalog, read_commandcode_model_catalog, read_gemini_model_catalog,
    read_groq_model_catalog, read_mistral_model_catalog, read_nvidia_model_catalog,
    read_openai_model_catalog, read_openrouter_model_catalog, read_poe_model_catalog,
    read_river_model_catalog, read_sensenova_model_catalog, read_together_model_catalog,
    read_zenmux_model_catalog,
};
pub use qwen_catalog::read_qwen_model_catalog;
mod accio_oauth;
mod antigravity_oauth;
mod chatgpt_oauth;
mod cursor_import;
pub(crate) use cursor_import::mount as mount_cursor_import;
mod dim_oauth;
pub use dim_oauth::{act_dim_oauth, create_dim_oauth, dim_oauth_no_store, get_dim_oauth};
mod dim_catalog;
mod luma_files;
pub(crate) use luma_files::mount as mount_luma_files;
mod luma_tasks;
pub(crate) use luma_tasks::mount as mount_luma_tasks;
mod luma_mcp;
pub(crate) use luma_mcp::mount as mount_luma_mcp;
mod luma_oauth;
pub(crate) use luma_oauth::mount as mount_luma_oauth;
mod nous_catalog;
mod nous_oauth;
pub use dim_catalog::read_dim_model_catalog;
mod sap_deployments;
pub(crate) use nous_oauth::mount as mount_nous_oauth;
pub(crate) use sap_deployments::mount_sap_deployments;
mod lobsterai_catalog;
mod lobsterai_oauth;
pub(crate) use lobsterai_oauth::mount as mount_lobsterai_oauth;
mod quick_oauth;
pub(crate) use quick_oauth::mount as mount_quick_oauth;
mod freebuff_catalog;
mod freebuff_claim;
mod freebuff_pending;
pub use freebuff_pending::{decide_freebuff_purchase, read_freebuff_pending_purchases};
#[cfg(all(test, feature = "line-freebuff-web-reverse-api"))]
mod freebuff_pending_tests;
pub use freebuff_claim::{end_freebuff_claim, read_freebuff_claim};
mod freebuff_device;
mod freebuff_inspection;
#[cfg(all(test, feature = "line-freebuff-web-reverse-api"))]
mod freebuff_inspection_tests;
pub use freebuff_device::{read_freebuff_device_state, register_freebuff_device};
pub use freebuff_inspection::inspect_freebuff_session;
mod freebuff_login;
pub use freebuff_catalog::read_freebuff_model_catalog;
mod grok_oauth;
mod kiro_oauth;
mod vertex_oauth;
pub use accio_oauth::{act_accio_oauth, create_accio_oauth, get_accio_oauth};
pub use antigravity_oauth::{
    act_antigravity_oauth, create_antigravity_oauth, get_antigravity_oauth,
};
pub use freebuff_login::{
    act_freebuff_login, create_freebuff_login, freebuff_login_no_store, get_freebuff_login,
};
pub use grok_oauth::{act_grok_oauth, create_grok_oauth, get_grok_oauth};
pub use kiro_oauth::{act_kiro_oauth, create_kiro_oauth, get_kiro_oauth, kiro_oauth_no_store};
pub use vertex_oauth::{
    act_vertex_oauth, create_vertex_oauth, get_vertex_oauth, vertex_oauth_no_store,
};
mod chatgpt_web_browser;
mod chatgpt_web_login;
pub use chatgpt_catalog::read_chatgpt_model_catalog;
pub use chatgpt_web_browser::capture_web_browser;
pub(crate) mod backup;
mod credential_secret;
pub(crate) mod diagnostics;
mod discovery;
pub(crate) mod lan_sharing;
pub(crate) mod naccount;
pub(crate) mod proxy_settings;
pub use credential_secret::reveal_credential_key;
mod probes;
pub use discovery::discover_account;
mod test_results;
pub use chatgpt_oauth::{act_chatgpt_oauth, create_chatgpt_oauth, get_chatgpt_oauth};
pub use test_results::{read_provider_test_results, read_provider_test_results_post};
mod management_keys;
mod revisions;
mod route_config;
mod sessions;
pub use management_keys::{list_management_keys, mutate_management_key};

pub use probes::{probe_console_credential, probe_console_provider};
pub use revisions::{get_route_config_revision, list_route_config_revisions};
pub use route_config::{commit_route_config, get_route_config, validate_route_config};
pub use sessions::{
    bootstrap_console_admin, confirm_console_secret_access, get_bootstrap_status,
    logout_console_session, rotate_console_session, verify_console_session,
};

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::extract::{ConnectInfo, Path, State};
use axum::http::{
    header::AUTHORIZATION,
    header::{CACHE_CONTROL, ETAG},
    HeaderMap, HeaderValue, StatusCode,
};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::console::secrets::{redact_route_document, SecretPatch};
use crate::console::{
    gemini_auth_session_manager, ConsoleRequestContext, CreateGeminiAuthSessionInput,
    GeminiAuthFamily, RouteConfigRuntimeError,
};
use crate::error::GatewayError;
use crate::http::extractors::OptionalBearerToken;
use crate::provider_runtime::ProviderPayloadProbeStatus;
use crate::routing::config::{ActiveConfigSource, RouteConfigSnapshot, RouteConfigYaml};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapRequest {
    pub token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmSecretAccessRequest {
    pub token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RotateSessionRequest {
    pub new_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRouteConfigRequest {
    pub expected_revision: String,
    pub document: RouteConfigYaml,
    #[serde(default)]
    pub secret_patches: Vec<SecretPatch>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateRouteConfigRequest {
    pub document: RouteConfigYaml,
    #[serde(default)]
    pub secret_patches: Vec<SecretPatch>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateGeminiAuthSessionRequest {
    pub target_family: GeminiAuthFamily,
    pub provider_id: String,
    #[serde(default)]
    pub account_label: Option<String>,
    #[serde(default)]
    pub web_session_json: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<String>,
}

pub type CredentialProbeResponse = crate::provider_runtime::test_results::TestRunResult;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderProbeResponse {
    pub provider_id: String,
    pub status: ProviderPayloadProbeStatus,
    pub message: String,
    pub checked_at: String,
    pub total_count: usize,
    pub passed_count: usize,
    pub failed_count: usize,
    pub unsupported_count: usize,
    pub results: Vec<CredentialProbeResponse>,
}

pub async fn create_gemini_auth_session(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CreateGeminiAuthSessionRequest>,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    let actor = state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    let provider_id = body.provider_id.trim();
    if provider_id.is_empty() {
        return Err(
            GatewayError::bad_request("Gemini auth session providerId is required.")
                .with_code("console_gemini_auth_provider_required"),
        );
    }
    let snapshot = state.route_config.snapshot();
    let provider = snapshot
        .document()
        .providers
        .iter()
        .find(|provider| provider.id == provider_id)
        .ok_or_else(|| GatewayError::not_found("网页登录导入的目标服务商不存在。"))?;
    if !body
        .target_family
        .matches_provider_preset(provider.preset.as_deref().unwrap_or_default())
    {
        return Err(
            GatewayError::bad_request("网页登录导入类型与目标服务商模板不匹配。")
                .with_code("console_web_auth_provider_mismatch"),
        );
    }
    if body
        .account_label
        .as_deref()
        .is_some_and(|label| label.chars().count() > 128 || label.chars().any(char::is_control))
    {
        return Err(GatewayError::bad_request(
            "账号名称不能超过 128 个字符或包含控制字符。",
        ));
    }
    let input = CreateGeminiAuthSessionInput {
        target_family: body.target_family,
        provider_id: provider_id.to_string(),
        account_label: body.account_label,
    };
    let session = if let Some(source) = body.web_session_json {
        state.console_auth.verify_secret_grant(
            &request,
            &actor,
            headers
                .get("x-secret-grant")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default(),
        )?;
        if body.expected_revision.as_deref() != Some(snapshot.revision().id()) {
            return Err(GatewayError::conflict("配置已改变，请重新打开账号导入。"));
        }
        let origin = match input.target_family {
            GeminiAuthFamily::AistudioWeb => "https://aistudio.google.com",
            GeminiAuthFamily::FlowmusicWeb => "https://www.flowmusic.app",
            GeminiAuthFamily::FlowWeb => "https://flow.google.com",
            GeminiAuthFamily::StitchWeb => "https://stitch.withgoogle.com",
            _ => "https://gemini.google.com",
        };
        if provider.base_url.trim_end_matches('/') != origin {
            return Err(GatewayError::bad_request(
                "网页 JSON 导入仅支持对应服务的官方地址。",
            ));
        }
        if input.target_family == GeminiAuthFamily::FlowmusicWeb {
            crate::console::gemini_auth_sessions::import_flowmusic_session(input, &source).await?
        } else {
            crate::console::google_web_json::import(input, &source).await?
        }
    } else {
        if body.expected_revision.is_some() {
            return Err(GatewayError::bad_request(
                "网页 JSON 导入缺少 webSessionJson；不会回退到网页登录。",
            ));
        }
        gemini_auth_session_manager().create_session(input)
    };
    Ok(json_with_no_store(
        serde_json::json!({ "session": session }),
    ))
}

pub async fn get_gemini_auth_session(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    let normalized_session_id = session_id.trim();
    let session = gemini_auth_session_manager()
        .get_session(normalized_session_id)
        .ok_or_else(|| {
            GatewayError::not_found(format!(
                "Gateway Gemini auth session '{}' was not found",
                normalized_session_id
            ))
            .with_code("console_gemini_auth_session_not_found")
        })?;
    Ok(json_with_no_store(
        serde_json::json!({ "session": session }),
    ))
}

pub async fn complete_gemini_auth_session(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    let normalized_session_id = session_id.trim();
    let manager = gemini_auth_session_manager();
    if manager.get_session(normalized_session_id).is_none() {
        return Err(GatewayError::not_found(format!(
            "Gateway Gemini auth session '{}' was not found",
            normalized_session_id
        ))
        .with_code("console_gemini_auth_session_not_found"));
    }
    let session = manager
        .request_manual_completion(normalized_session_id)
        .map_err(|message| {
            GatewayError::bad_request(message)
                .with_code("console_gemini_auth_manual_completion_failed")
        })?;
    Ok(json_with_no_store(
        serde_json::json!({ "session": session }),
    ))
}

fn route_config_payload(
    state: &AppState,
    snapshot: &Arc<RouteConfigSnapshot>,
) -> Result<Value, GatewayError> {
    let redacted =
        redact_route_document(snapshot.document()).map_err(secret_patch_to_gateway_error)?;
    Ok(serde_json::json!({
        "revision": snapshot.revision(),
        "source": active_source_name(snapshot.source()),
        "diagnostics": snapshot.diagnostics(),
        "requiresRepair": snapshot.diagnostics().requires_repair(),
        "document": redacted.document,
        "secrets": redacted.secrets,
        "mutationSupported": state
            .route_config_runtime
            .as_ref()
            .and_then(|runtime| runtime.coordinator())
            .is_some(),
    }))
}

pub(super) fn required_console_management_token<'a>(
    bearer_token: Option<&'a str>,
    headers: &'a HeaderMap,
) -> Result<&'a str, GatewayError> {
    headers
        .get("x-management-token")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            headers
                .get("x-internal-api-key")
                .and_then(|value| value.to_str().ok())
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .or(bearer_token)
        .or_else(|| {
            headers
                .get(AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.strip_prefix("Bearer "))
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .ok_or_else(|| {
            GatewayError::unauthorized("Management token is required")
                .with_code("console_management_token_invalid")
        })
}

pub(super) fn console_request_context(
    headers: &HeaderMap,
    connect_info: Option<&ConnectInfo<SocketAddr>>,
) -> ConsoleRequestContext {
    let client_ip = connect_info
        .map(|connect| connect.0.ip())
        .or_else(|| {
            headers
                .get("x-gateway-client-ip")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse::<IpAddr>().ok())
        })
        .unwrap_or(IpAddr::from([127, 0, 0, 1]));
    let origin_key = headers
        .get("origin")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            headers
                .get("host")
                .and_then(|value| value.to_str().ok())
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "local".to_string());
    ConsoleRequestContext::new(client_ip, origin_key)
}

pub(super) fn json_with_no_store(value: Value) -> Response {
    let mut response = Json(value).into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[allow(dead_code)]
fn json_with_no_store_and_etag(value: Value, revision_id: &str) -> Response {
    let mut response = json_with_no_store(value);
    response.headers_mut().insert(
        ETAG,
        HeaderValue::from_str(&format!("\"{revision_id}\"")).expect("valid revision etag"),
    );
    response
}

pub(super) fn not_modified_with_etag(revision_id: &str) -> Response {
    let mut response = StatusCode::NOT_MODIFIED.into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        ETAG,
        HeaderValue::from_str(&format!("\"{revision_id}\"")).expect("valid revision etag"),
    );
    response
}

fn active_source_name(source: ActiveConfigSource) -> &'static str {
    match source {
        ActiveConfigSource::Yaml => "yaml",
        ActiveConfigSource::Redis => "redis",
        ActiveConfigSource::Database => "database",
        ActiveConfigSource::Recovered => "recovered",
    }
}

fn secret_patch_to_gateway_error(error: crate::console::secrets::SecretPatchError) -> GatewayError {
    let mut gateway_error = GatewayError::bad_request(error.to_string()).with_code(error.code());
    if matches!(
        error.code(),
        "secret_mask_sentinel_rejected" | "secret_value_must_use_patch"
    ) {
        gateway_error.http_status = Some(422);
    }
    gateway_error
}

fn runtime_error_to_gateway_error(error: RouteConfigRuntimeError) -> GatewayError {
    match error.code() {
        "console_revision_conflict" => {
            GatewayError::conflict(error.to_string()).with_code(error.code())
        }
        "console_route_validation_failed" | "console_mutation_not_supported" => {
            GatewayError::bad_request(error.to_string()).with_code(error.code())
        }
        "console_redis_unavailable"
        | "console_redis_invalid_state"
        | "console_recovery_required"
        | "console_redis_indeterminate" => {
            GatewayError::service_unavailable(error.to_string()).with_code(error.code())
        }
        code if code.starts_with("console_") => {
            GatewayError::bad_request(error.to_string()).with_code(code)
        }
        _ => GatewayError::service_unavailable(error.to_string()).with_code(error.code()),
    }
}
