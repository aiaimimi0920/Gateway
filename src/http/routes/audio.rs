use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    body::{Body, Bytes},
    extract::{FromRequest, Multipart, Query, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::Engine;
use serde_json::{Map, Value};

use crate::error::GatewayError;
use crate::http::extractors::{JsonBody, OptionalBearerToken};
use crate::http::request_headers::apply_public_request_headers;
use crate::pipeline::{run_pipeline, BinaryPipelineResponse, PipelineContext, PipelineOutput};
use crate::protocol::canonical::audio::{
    register_raw_audio_upload, RawAudioUpload, RAW_AUDIO_UPLOAD_ID_KEY,
};
use crate::protocol::openai::{normalize_audio_speech, normalize_audio_transcriptions};
use crate::state::AppState;

pub async fn handle_audio_transcriptions(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    Query(query_params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    raw_body_bytes: Bytes,
) -> Result<Response, GatewayError> {
    let raw_content_type = headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let mut multipart_request = axum::extract::Request::new(Body::from(raw_body_bytes.clone()));
    *multipart_request.headers_mut() = headers.clone();
    let mut multipart = Multipart::from_request(multipart_request, &())
        .await
        .map_err(|error| {
            GatewayError::bad_request(format!(
                "Invalid multipart audio transcription body: {error}"
            ))
        })?;

    let mut body = Map::new();
    let mut single_file: Option<(Option<String>, String, Bytes)> = None;
    let mut file_field_count = 0usize;
    let mut passthrough_eligible = true;

    while let Some(field) = multipart.next_field().await.map_err(|error| {
        GatewayError::bad_request(format!(
            "Invalid multipart audio transcription body: {error}"
        ))
    })? {
        let Some(name) = field.name().map(str::to_string) else {
            passthrough_eligible = false;
            continue;
        };

        let normalized_name = name.trim_end_matches("[]").to_string();
        if name == "file" || field.file_name().is_some() {
            file_field_count += 1;
            if name != "file" || file_field_count > 1 {
                passthrough_eligible = false;
                single_file = None;
            }
            let mime_type = field
                .content_type()
                .map(str::to_string)
                .unwrap_or_else(|| "application/octet-stream".to_string());
            let file_name = field.file_name().map(str::to_string);
            let bytes = field.bytes().await.map_err(|error| {
                GatewayError::bad_request(format!("Invalid audio upload payload: {error}"))
            })?;
            if file_field_count == 1 && name == "file" {
                single_file = Some((file_name.clone(), mime_type.clone(), bytes));
            }
            // Preserve duplicates for validation instead of silently transcribing the last file.
            insert_form_value(
                &mut body,
                &normalized_name,
                serde_json::json!({
                    "file_name": file_name,
                    "mime_type": mime_type,
                }),
            );
            continue;
        }

        let text = field.text().await.map_err(|error| {
            GatewayError::bad_request(format!("Invalid audio transcription field: {error}"))
        })?;
        insert_form_value(&mut body, &normalized_name, Value::String(text));
    }

    let requested_model = body
        .get("model")
        .and_then(Value::as_str)
        .map(str::to_string);
    let _raw_audio_guard = if let Some((file_name, mime_type, file_bytes)) = single_file {
        if may_route_to_inline_base64_adapter(&state, requested_model.as_deref()) {
            if let Some(file_obj) = body.get_mut("file").and_then(Value::as_object_mut) {
                file_obj.insert(
                    "base64".to_string(),
                    Value::String(base64::engine::general_purpose::STANDARD.encode(&file_bytes)),
                );
            }
        }
        let guard = register_raw_audio_upload(RawAudioUpload {
            raw_body_bytes: passthrough_eligible.then_some(raw_body_bytes),
            raw_content_type: passthrough_eligible.then_some(raw_content_type).flatten(),
            original_model: requested_model,
            original_field_count: body.len(),
            file_bytes,
            file_name,
            mime_type,
        });
        if let Some(file_obj) = body.get_mut("file").and_then(Value::as_object_mut) {
            file_obj.insert(
                RAW_AUDIO_UPLOAD_ID_KEY.to_string(),
                Value::from(guard.scope_id()),
            );
        }
        Some(guard)
    } else {
        None
    };

    let canonical = normalize_audio_transcriptions(Value::Object(body))?;
    let mut ctx = PipelineContext::new(canonical, token);
    apply_public_request_headers(
        &mut ctx,
        &headers,
        &state.config,
        state.console_auth.as_ref(),
        &[],
    )?;
    ctx.query_params = query_params;

    match run_pipeline(ctx, &state).await? {
        PipelineOutput::Json(v) => Ok(Json(v).into_response()),
        PipelineOutput::Sse(_) => Err(GatewayError::server_error(
            "Audio transcription endpoint unexpectedly produced a streaming response",
        )),
        PipelineOutput::Binary(binary) => Ok(binary_into_response(binary)),
    }
}

fn may_route_to_inline_base64_adapter(state: &AppState, requested_model: Option<&str>) -> bool {
    let snapshot = state.route_config.snapshot();
    let needs_inline_base64 =
        |adapter: &str| adapter.starts_with("gemini_") || adapter.starts_with("aistudio_");
    let candidates = snapshot.resolve_candidates(requested_model);
    if !candidates.is_empty() {
        return candidates.iter().any(|c| needs_inline_base64(&c.adapter));
    }
    snapshot
        .compiled()
        .providers
        .iter()
        .any(|provider| needs_inline_base64(&provider.payload.adapter))
}

pub async fn handle_audio_speech(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    Query(query_params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    JsonBody(body): JsonBody,
) -> Result<Response, GatewayError> {
    let canonical = normalize_audio_speech(body)?;
    let mut ctx = PipelineContext::new(canonical, token);
    apply_public_request_headers(
        &mut ctx,
        &headers,
        &state.config,
        state.console_auth.as_ref(),
        &[],
    )?;
    ctx.query_params = query_params;

    match run_pipeline(ctx, &state).await? {
        PipelineOutput::Json(v) => Ok(Json(v).into_response()),
        PipelineOutput::Sse(_) => Err(GatewayError::server_error(
            "Audio speech endpoint unexpectedly produced a streaming response",
        )),
        PipelineOutput::Binary(binary) => Ok(binary_into_response(binary)),
    }
}

fn insert_form_value(body: &mut Map<String, Value>, key: &str, value: Value) {
    if let Some(existing) = body.get_mut(key) {
        match existing {
            Value::Array(values) => values.push(value),
            other => {
                let previous = other.take();
                *other = Value::Array(vec![previous, value]);
            }
        }
    } else {
        body.insert(key.to_string(), value);
    }
}

fn binary_into_response(binary: BinaryPipelineResponse) -> Response {
    let mut response = Response::builder().status(StatusCode::OK);
    if let Some(content_type) = binary.content_type.as_deref() {
        response = response.header("content-type", content_type);
    }
    for (name, value) in binary.extra_headers {
        if let (Ok(header_name), Ok(header_value)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(&value),
        ) {
            response = response.header(header_name, header_value);
        }
    }

    response
        .body(axum::body::Body::from(binary.body))
        .expect("valid binary response")
}
