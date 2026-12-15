use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    extract::{FromRequest, Multipart, Query, Request, State},
    http::{header::CONTENT_TYPE, HeaderMap},
    response::{IntoResponse, Response},
    Json,
};
use base64::Engine;
use serde_json::{json, Value};

use crate::error::GatewayError;
use crate::http::extractors::OptionalBearerToken;
use crate::http::request_headers::apply_public_request_headers;
use crate::pipeline::{run_pipeline, PipelineContext, PipelineOutput};
use crate::protocol::gemini_business::{normalize_image_edits, normalize_image_generations};
use crate::protocol::producer;
use crate::state::AppState;

pub async fn handle_image_generations(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    Query(query_params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    crate::http::extractors::JsonBody(body): crate::http::extractors::JsonBody,
) -> Result<Response, GatewayError> {
    let canonical = if body.get("type").and_then(Value::as_str) == Some("layering") {
        crate::protocol::luma_agents::normalize_layering(body)?
    } else if producer::should_use_image_generations(&body) {
        producer::normalize_image_generations(body)?
    } else {
        normalize_image_generations(body)?
    };
    let mut ctx = PipelineContext::new(canonical, token);
    apply_common_headers(
        &mut ctx,
        &headers,
        &state.config,
        state.console_auth.as_ref(),
    )?;
    ctx.query_params = query_params;

    let output = match run_pipeline(ctx, &state).await {
        Ok(output) => output,
        Err(error) => {
            tracing::error!(
                route = "/v1/images/generations",
                code = error.code.as_deref().unwrap_or("<none>"),
                status = error.http_status.unwrap_or(500),
                message = %error.message,
                "image pipeline failed"
            );
            return Err(error);
        }
    };

    match output {
        PipelineOutput::Json(v) => Ok(Json(v).into_response()),
        PipelineOutput::Sse(_) => Err(GatewayError::server_error(
            "Image generation endpoints do not support streaming responses.",
        )
        .with_code("image_streaming_not_supported")),
        PipelineOutput::Binary(_) => Err(GatewayError::server_error(
            "unexpected binary response for image generation endpoint",
        )),
    }
}

pub async fn handle_image_edits(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    Query(query_params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    request: Request,
) -> Result<Response, GatewayError> {
    let (body, lossy_multipart) = if request_uses_multipart(&headers) {
        let multipart = Multipart::from_request(request, &state)
            .await
            .map_err(|e| {
                GatewayError::bad_request(format!("Invalid multipart image edit body: {e}"))
            })?;
        parse_image_edit_multipart_body(multipart).await?
    } else {
        let crate::http::extractors::JsonBody(body) =
            crate::http::extractors::JsonBody::from_request(request, &state).await?;
        (body, false)
    };

    let canonical = normalize_edit(body)?;
    let mut ctx = PipelineContext::new(canonical, token);
    apply_common_headers(
        &mut ctx,
        &headers,
        &state.config,
        state.console_auth.as_ref(),
    )?;
    ctx.query_params = query_params;

    let output =
        match crate::protocol::images_ingress::within(lossy_multipart, run_pipeline(ctx, &state))
            .await
        {
            Ok(output) => output,
            Err(error) => {
                tracing::error!(
                    route = "/v1/images/edits",
                    code = error.code.as_deref().unwrap_or("<none>"),
                    status = error.http_status.unwrap_or(500),
                    message = %error.message,
                    "image pipeline failed"
                );
                return Err(error);
            }
        };

    match output {
        PipelineOutput::Json(v) => Ok(Json(v).into_response()),
        PipelineOutput::Sse(_) => Err(GatewayError::server_error(
            "Image edit endpoints do not support streaming responses.",
        )
        .with_code("image_streaming_not_supported")),
        PipelineOutput::Binary(_) => Err(GatewayError::server_error(
            "unexpected binary response for image edit endpoint",
        )),
    }
}

fn normalize_edit(
    body: Value,
) -> Result<crate::protocol::canonical::CanonicalRelayRequest, GatewayError> {
    if body.get("image_operation").is_some() {
        return Err(unsupported_operation());
    }
    if body.get("source").is_some_and(|v| !v.is_null()) {
        crate::protocol::luma_agents::normalize_source_edit(body)
    } else {
        normalize_image_edits(body)
    }
}

fn unsupported_operation() -> GatewayError {
    GatewayError::bad_request("The image_operation field is not supported.")
        .with_code("unsupported_image_operation")
}

fn request_uses_multipart(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_ascii_lowercase().contains("multipart/form-data"))
        .unwrap_or(false)
}

async fn parse_image_edit_multipart_body(
    mut multipart: Multipart,
) -> Result<(Value, bool), GatewayError> {
    let mut prompt: Option<String> = None;
    let mut model: Option<String> = None;
    let mut n: Option<u64> = None;
    let mut size: Option<String> = None;
    let mut response_format: Option<String> = None;
    let mut quality: Option<String> = None;
    let mut style: Option<String> = None;
    let mut images: Vec<Value> = Vec::new();
    let mut mask: Option<Value> = None;
    let mut additional = serde_json::Map::new();
    let mut seen = std::collections::HashSet::new();
    let mut lossy = false;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| GatewayError::bad_request(format!("Invalid multipart image edit body: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if !matches!(name.as_str(), "image" | "image[]") && !seen.insert(name.clone()) {
            lossy = true;
        }
        match name.as_str() {
            "image_operation" => return Err(unsupported_operation()),
            "prompt" => {
                prompt = Some(field.text().await.map_err(|e| {
                    GatewayError::bad_request(format!("Invalid prompt field: {e}"))
                })?);
            }
            "model" => {
                model =
                    Some(field.text().await.map_err(|e| {
                        GatewayError::bad_request(format!("Invalid model field: {e}"))
                    })?);
            }
            "n" => {
                let raw = field
                    .text()
                    .await
                    .map_err(|e| GatewayError::bad_request(format!("Invalid n field: {e}")))?;
                let parsed = raw.trim().parse::<u64>().map_err(|_| {
                    GatewayError::bad_request("Field `n` must be a positive integer.")
                })?;
                lossy |= parsed == 0;
                n = Some(parsed.max(1));
            }
            "size" => {
                size =
                    Some(field.text().await.map_err(|e| {
                        GatewayError::bad_request(format!("Invalid size field: {e}"))
                    })?);
            }
            "response_format" => {
                response_format = Some(field.text().await.map_err(|e| {
                    GatewayError::bad_request(format!("Invalid response_format field: {e}"))
                })?);
            }
            "quality" => {
                quality = Some(field.text().await.map_err(|e| {
                    GatewayError::bad_request(format!("Invalid quality field: {e}"))
                })?);
            }
            "style" => {
                style =
                    Some(field.text().await.map_err(|e| {
                        GatewayError::bad_request(format!("Invalid style field: {e}"))
                    })?);
            }
            "image" | "image[]" | "mask" => {
                let mime_type = field
                    .content_type()
                    .map(str::to_string)
                    .unwrap_or_else(|| "image/png".to_string());
                let bytes = field.bytes().await.map_err(|e| {
                    GatewayError::bad_request(format!("Invalid uploaded image data: {e}"))
                })?;
                let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
                let upload = json!({
                    "mime_type": mime_type,
                    "base64": encoded,
                });
                if name == "mask" {
                    mask = Some(upload);
                } else {
                    images.push(upload);
                }
            }
            "background" | "image_size" | "aspect_ratio" | "output_format" => {
                let value = field
                    .text()
                    .await
                    .map_err(|_| GatewayError::bad_request("Invalid image option."))?;
                additional.insert(name, json!(value));
            }
            _ => {
                // Ignore unknown multipart fields for compatibility.
                // Strict product contracts can reject this loss without changing legacy providers.
                lossy = true;
            }
        }
    }

    let mut body = additional;
    if let Some(prompt) = prompt {
        body.insert("prompt".to_string(), Value::String(prompt));
    }
    if let Some(model) = model {
        body.insert("model".to_string(), Value::String(model));
    }
    if let Some(n) = n {
        body.insert("n".to_string(), json!(n));
    }
    if let Some(size) = size {
        body.insert("size".to_string(), Value::String(size));
    }
    if let Some(response_format) = response_format {
        body.insert(
            "response_format".to_string(),
            Value::String(response_format),
        );
    }
    if let Some(quality) = quality {
        body.insert("quality".to_string(), Value::String(quality));
    }
    if let Some(style) = style {
        body.insert("style".to_string(), Value::String(style));
    }
    if !images.is_empty() {
        body.insert("images".to_string(), Value::Array(images));
    }
    if let Some(mask) = mask {
        body.insert("mask".to_string(), mask);
    }

    Ok((Value::Object(body), lossy))
}

fn apply_common_headers(
    ctx: &mut PipelineContext,
    headers: &HeaderMap,
    config: &crate::config::Config,
    console_auth: &crate::console::ConsoleAuthRuntime,
) -> Result<(), GatewayError> {
    apply_public_request_headers(
        ctx,
        headers,
        config,
        console_auth,
        &[
            "cookie",
            "origin",
            "referer",
            "user-agent",
            "accept-language",
            "accept",
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::http::request_headers::TestConsoleAuthFixture;
    use crate::protocol::producer;

    #[test]
    fn image_edits_reject_legacy_json_before_source_dispatch() {
        for value in [Value::Null, json!("edit")] {
            let err = normalize_edit(json!({"source":"a","image_operation":value}))
                .err()
                .unwrap();
            assert_eq!(err.http_status, Some(400));
            assert_eq!(err.code.as_deref(), Some("unsupported_image_operation"));
        }
    }

    #[tokio::test]
    async fn gemini_image_edits_reject_multipart_instead_of_losing_the_operation() {
        let body = "--example\r\nContent-Disposition: form-data; name=\"image_operation\"\r\n\r\nmask\r\n--example--\r\n";
        let req = Request::builder()
            .header(CONTENT_TYPE, "multipart/form-data; boundary=example")
            .body(axum::body::Body::from(body))
            .unwrap();
        let multipart = Multipart::from_request(req, &()).await.unwrap();
        let error = parse_image_edit_multipart_body(multipart)
            .await
            .unwrap_err();
        assert_eq!(error.http_status, Some(400));
        assert_eq!(error.code.as_deref(), Some("unsupported_image_operation"));
    }

    #[tokio::test]
    async fn image_edits_preserve_mixed_array_uploads_without_loss() {
        let mut body = String::new();
        for (name, data) in [("image[]", "a"), ("image", "b"), ("image[]", "c")] {
            body.push_str(&format!(
                "--test\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n{data}\r\n"
            ));
        }
        body.push_str("--test--\r\n");
        let req = Request::builder()
            .header(CONTENT_TYPE, "multipart/form-data; boundary=test")
            .body(axum::body::Body::from(body))
            .unwrap();
        let multipart = Multipart::from_request(req, &()).await.unwrap();
        let (parsed, lossy) = parse_image_edit_multipart_body(multipart).await.unwrap();
        assert!(!lossy);
        let uploads =
            ["YQ==", "Yg==", "Yw=="].map(|data| json!({"mime_type":"image/png","base64":data}));
        assert_eq!(parsed, json!({"images": uploads}));
    }

    fn make_config() -> Config {
        make_config_with_management_token(None)
    }

    fn make_config_with_management_token(gateway_management_token: Option<&str>) -> Config {
        Config {
            console: Default::default(),
            runtime_role: crate::config::GatewayRuntimeRole::Standalone,
            storage_mode: Default::default(),
            port: 4200,
            redis_url: "redis://localhost".to_string(),
            database_url: None,
            upstream_timeout_secs: 30,
            max_request_body_bytes: 1024 * 1024,
            max_body_chat_completions_bytes: 1024 * 1024,
            max_body_completions_bytes: 1024 * 1024,
            max_body_messages_bytes: 1024 * 1024,
            max_body_responses_bytes: 1024 * 1024,
            max_body_embeddings_bytes: 1024 * 1024,
            max_body_audio_transcriptions_bytes: 8 * 1024 * 1024,
            max_body_audio_speech_bytes: 1024 * 1024,
            max_body_search_bytes: 512 * 1024,
            max_body_fetch_bytes: 512 * 1024,
            max_body_research_bytes: 512 * 1024,
            max_body_images_generations_bytes: 1024 * 1024,
            max_body_images_edits_bytes: 1024 * 1024,
            max_body_music_bytes: 1024 * 1024,
            max_body_videos_bytes: 1024 * 1024,
            response_cache_ttl_secs: 300,
            response_cache_max_size_bytes: 512 * 1024,
            quota_pre_deduct_estimate_ratio: 1.2,
            usage_report_batch_size: 100,
            provider_probe_interval_secs: 30,
            log_level: "info".to_string(),
            gateway_api_key: None,
            gateway_api_key_secret: None,
            gateway_management_token: gateway_management_token.map(str::to_string),
            gateway_keepalive_bearer_token: None,
            default_project_id: "platform-default-project".to_string(),
            gateway_inbound_api_key_header_aliases: Vec::new(),
            provider_credential_folder_sync_enabled: false,
            provider_credential_folder_sync_root_dir: None,
            provider_credential_folder_sync_interval_secs: 30,
            provider_credential_folder_sync_import_enabled: true,
            provider_credential_folder_sync_export_enabled: true,
            provider_credential_folder_sync_watch_enabled: true,
            provider_credential_folder_sync_watch_debounce_millis: 1500,
            provider_credential_folder_sync_delete_missing: false,
            provider_credential_refresh_enabled: true,
            provider_credential_refresh_interval_secs: 3600,
            provider_credential_refresh_before_secs: 86_400,
            provider_credential_refresh_batch_limit: 100,
            provider_credential_refresh_lock_ttl_secs: 300,
            credential_stock_monitor_enabled: true,
            credential_stock_monitor_interval_secs: 60,
            credential_pool_automation: Default::default(),
            splitter_worker_executable_path: None,
            splitter_initial_worker_port: 4201,
            splitter_ready_timeout_secs: 120,
            splitter_ready_poll_interval_millis: 500,
            splitter_reload_shutdown_timeout_secs: 600,
        }
    }

    #[test]
    fn apply_common_headers_forwards_producer_image_headers() {
        let canonical = producer::normalize_image_generations(json!({
            "prompt": "banana",
            "type": "clip"
        }))
        .unwrap();
        let mut ctx = PipelineContext::new(canonical, None);
        let mut headers = HeaderMap::new();
        headers.insert("x-internal-api-key", "management-token".parse().unwrap());
        headers.insert("x-credential-ref", "cred-1".parse().unwrap());
        headers.insert("x-neuro-user", "user-1".parse().unwrap());
        headers.insert("cookie", "sb-sb-auth-token.0=alpha".parse().unwrap());
        headers.insert("origin", "https://www.producer.ai".parse().unwrap());

        let config = make_config_with_management_token(Some("management-token"));
        let auth = TestConsoleAuthFixture::with_environment_token("management-token");
        apply_common_headers(&mut ctx, &headers, &config, &auth.runtime).unwrap();

        assert_eq!(
            ctx.request_headers
                .get("x-credential-ref")
                .map(String::as_str),
            Some("cred-1")
        );
        assert_eq!(
            ctx.request_headers.get("x-neuro-user").map(String::as_str),
            Some("user-1")
        );
        assert_eq!(
            ctx.request_headers.get("cookie").map(String::as_str),
            Some("sb-sb-auth-token.0=alpha")
        );
        assert_eq!(
            ctx.request_headers.get("origin").map(String::as_str),
            Some("https://www.producer.ai")
        );
    }

    #[test]
    fn apply_common_headers_does_not_forward_trusted_headers_without_management_token() {
        let canonical = producer::normalize_image_generations(json!({
            "prompt": "banana",
            "type": "clip"
        }))
        .unwrap();
        let mut ctx = PipelineContext::new(canonical, None);
        let mut headers = HeaderMap::new();
        headers.insert("x-credential-ref", "cred-1".parse().unwrap());
        headers.insert("x-neuro-user", "user-1".parse().unwrap());
        headers.insert("cookie", "sb-sb-auth-token.0=alpha".parse().unwrap());
        headers.insert("origin", "https://www.producer.ai".parse().unwrap());

        let config = make_config();
        let auth = TestConsoleAuthFixture::without_management_token();
        apply_common_headers(&mut ctx, &headers, &config, &auth.runtime).unwrap();

        assert_eq!(ctx.request_headers.get("x-credential-ref"), None);
        assert_eq!(ctx.request_headers.get("x-neuro-user"), None);
        assert_eq!(
            ctx.request_headers.get("cookie").map(String::as_str),
            Some("sb-sb-auth-token.0=alpha")
        );
        assert_eq!(
            ctx.request_headers.get("origin").map(String::as_str),
            Some("https://www.producer.ai")
        );
    }
}

#[cfg(test)]
#[path = "images_dots_tests.rs"]
mod dots_tests;
