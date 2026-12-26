//! Gemini native model discovery endpoints:
//! - `GET /v1beta/models` (paginated `ListModelsResponse` filtered by caller credential)
//! - `GET /v1beta/models/*action` (single-model `Model` lookup; rejects `:action` suffixes with 405)

use std::sync::Arc;

use axum::{
    extract::{OriginalUri, Path, State},
    http::{header::ALLOW, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::Serialize;

use crate::error::GatewayError;
use crate::http::extractors::OptionalBearerToken;
use crate::state::AppState;

const DEFAULT_PAGE_SIZE: usize = 50;
const MAX_PAGE_SIZE: usize = 1000;
const CURSOR_PREFIX: &str = "v1:";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiModelDescriptor {
    pub name: String,
    pub base_model_id: String,
    pub display_name: String,
    pub supported_generation_methods: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiListModelsResponse {
    models: Vec<GeminiModelDescriptor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_page_token: Option<String>,
}

struct ListModelsQuery {
    page_size: usize,
    after_model_id: Option<String>,
}

pub async fn handle_list_models(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let query = parse_list_query(uri.query())?;
    let descriptors = resolve_visible_gemini_models(&state, token.as_deref(), &headers).await?;

    let start = match query.after_model_id.as_deref() {
        Some(cursor_id) => {
            let cursor_lower = cursor_id.to_ascii_lowercase();
            descriptors.partition_point(|item| {
                item.base_model_id
                    .to_ascii_lowercase()
                    .cmp(&cursor_lower)
                    .then_with(|| item.base_model_id.as_str().cmp(cursor_id))
                    .is_le()
            })
        }
        None => 0,
    };

    let remaining = &descriptors[start..];
    let take = remaining.len().min(query.page_size);
    let page = remaining[..take].to_vec();
    let next_page_token = if start + take < descriptors.len() {
        page.last()
            .map(|last| encode_page_token(&last.base_model_id))
    } else {
        None
    };

    Ok(Json(GeminiListModelsResponse {
        models: page,
        next_page_token,
    })
    .into_response())
}

pub async fn handle_get_model(
    Path(action): Path<String>,
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    if uri.query().is_some_and(|q| !q.is_empty()) {
        return Err(GatewayError::bad_request(
            "Unsupported query parameter on Gemini model endpoint",
        ));
    }
    let normalized = action.trim_start_matches('/');
    if normalized.is_empty() {
        return Err(GatewayError::not_found("Gemini model path is empty"));
    }
    if normalized.contains(':') {
        let mut resp = StatusCode::METHOD_NOT_ALLOWED.into_response();
        resp.headers_mut()
            .insert(ALLOW, HeaderValue::from_static("POST"));
        return Ok(resp);
    }

    let target_id = normalized.strip_prefix("models/").unwrap_or(normalized);
    if target_id.is_empty() {
        return Err(GatewayError::not_found("Gemini model path is empty"));
    }

    let descriptors = resolve_visible_gemini_models(&state, token.as_deref(), &headers).await?;
    let found = descriptors
        .into_iter()
        .find(|item| item.base_model_id == target_id)
        .ok_or_else(|| GatewayError::not_found(format!("Model `{target_id}` not found")))?;

    Ok(Json(found).into_response())
}

async fn resolve_visible_gemini_models(
    state: &Arc<AppState>,
    token: Option<&str>,
    headers: &HeaderMap,
) -> Result<Vec<GeminiModelDescriptor>, GatewayError> {
    let resolved = super::models::resolve_visible_models(state, token, headers, false).await?;
    let route = &resolved.route;
    let has_route_providers = route.has_configured_providers();
    let pg_capabilities = if !has_route_providers {
        if let Some(pg_pool) = &state.pg_pool {
            Some(crate::db::load_gemini_model_capabilities_for_pg(pg_pool).await?)
        } else {
            None
        }
    } else {
        None
    };

    let admit = |p: &str, c: &str, m: &str| {
        crate::routing::admission::subject_allowed(state, route, p, Some(c), m)
    };
    let mut out = Vec::with_capacity(resolved.models.len());
    for info in resolved.models {
        let methods = if has_route_providers {
            route.gemini_methods_for_admitted_model(
                &info.id,
                resolved.group_constraint.as_ref(),
                resolved.provider_restriction.as_deref(),
                &admit,
            )
        } else if let Some(pg_caps) = &pg_capabilities {
            pg_caps.methods_for(&info.id)
        } else {
            Vec::new()
        };
        if methods.is_empty() {
            continue;
        }
        let thinking = super::models::model_has_gemini_thinking(&info.id).then_some(true);
        out.push(GeminiModelDescriptor {
            name: format!("models/{}", info.id),
            base_model_id: info.id.clone(),
            display_name: info.id,
            supported_generation_methods: methods,
            thinking,
        });
    }
    Ok(out)
}

fn parse_list_query(raw_query: Option<&str>) -> Result<ListModelsQuery, GatewayError> {
    let mut page_size: Option<usize> = None;
    let mut after_model_id: Option<String> = None;

    if let Some(raw) = raw_query.filter(|q| !q.is_empty()) {
        for (key, value) in url::form_urlencoded::parse(raw.as_bytes()) {
            match key.as_ref() {
                "pageSize" => {
                    if page_size.is_some() {
                        return Err(GatewayError::bad_request(
                            "Duplicate `pageSize` query parameter",
                        ));
                    }
                    let parsed: usize = value.parse().map_err(|_| {
                        GatewayError::bad_request("`pageSize` must be a positive integer")
                    })?;
                    if parsed == 0 {
                        return Err(GatewayError::bad_request("`pageSize` must be at least 1"));
                    }
                    page_size = Some(parsed.min(MAX_PAGE_SIZE));
                }
                "pageToken" => {
                    if after_model_id.is_some() {
                        return Err(GatewayError::bad_request(
                            "Duplicate `pageToken` query parameter",
                        ));
                    }
                    after_model_id = Some(decode_page_token(value.as_ref())?);
                }
                _ => {
                    return Err(GatewayError::bad_request(
                        "Unsupported query parameter on Gemini models endpoint",
                    ));
                }
            }
        }
    }

    Ok(ListModelsQuery {
        page_size: page_size.unwrap_or(DEFAULT_PAGE_SIZE),
        after_model_id,
    })
}

fn encode_page_token(model_id: &str) -> String {
    URL_SAFE_NO_PAD.encode(format!("{CURSOR_PREFIX}{model_id}"))
}

fn decode_page_token(token: &str) -> Result<String, GatewayError> {
    if token.is_empty() || token.len() > 512 {
        return Err(GatewayError::bad_request("Invalid `pageToken`"));
    }
    let bytes = URL_SAFE_NO_PAD
        .decode(token)
        .map_err(|_| GatewayError::bad_request("Invalid `pageToken`"))?;
    let decoded = std::str::from_utf8(&bytes)
        .map_err(|_| GatewayError::bad_request("Invalid `pageToken`"))?;
    let Some(model_id) = decoded.strip_prefix(CURSOR_PREFIX) else {
        return Err(GatewayError::bad_request("Invalid `pageToken`"));
    };
    if model_id.is_empty()
        || model_id.len() > crate::provider_model_id::MAX_MODEL_BYTES
        || model_id.chars().any(char::is_control)
    {
        return Err(GatewayError::bad_request("Invalid `pageToken`"));
    }
    Ok(model_id.to_string())
}
