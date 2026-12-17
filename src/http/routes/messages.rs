// ---------------------------------------------------------------------------
// http/routes/messages.rs — POST /v1/messages (Anthropic protocol)
// ---------------------------------------------------------------------------

use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    Json,
};

use crate::error::GatewayError;
use crate::http::extractors::OptionalBearerToken;
use crate::http::native_json::NativeJson;
use crate::http::request_headers::apply_public_request_headers;
use crate::http::sse::into_sse_response;
use crate::pipeline::{
    run_pipeline,
    token_counting::{self as pipeline_token_counting, TokenCountProtocol},
    PipelineContext, PipelineOutput,
};
use crate::protocol::anthropic::normalize_messages;
use crate::protocol::canonical::EndpointKind;
use crate::protocol::token_counting;
use crate::state::AppState;

/// POST /v1/messages
///
/// Accepts an Anthropic-compatible messages request, routes it through the
/// gateway pipeline, and returns either a JSON response or an SSE stream.
///
/// Supports `?beta=prompt-caching-2024-07-31` query parameter — when present,
/// the value is forwarded as the `anthropic-beta` header to the upstream API.
pub async fn handle_messages(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    Query(query_params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    NativeJson { value: body, wire }: NativeJson,
) -> Result<Response, GatewayError> {
    let canonical = normalize_messages(body)?;
    let mut ctx = PipelineContext::new(canonical, token);
    ctx.native_wire = Some(Arc::new(wire));
    populate_claude_context(&mut ctx, &headers, query_params, &state)?;

    match run_pipeline(ctx, &state).await? {
        PipelineOutput::Json(v) => Ok(Json(v).into_response()),
        PipelineOutput::Sse(stream) => {
            Ok(into_sse_response(stream, EndpointKind::Messages).into_response())
        }
        PipelineOutput::Binary(_) => Err(GatewayError::server_error(
            "unexpected binary response for messages endpoint",
        )),
    }
}

/// POST /v1/messages/count_tokens
///
/// Counts tokens for an Anthropic Messages request using a native exact
/// Anthropic upstream without initiating generation or charging quota.
pub async fn handle_count_tokens(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    Query(query_params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    NativeJson { value: body, wire }: NativeJson,
) -> Result<Response, GatewayError> {
    let canonical = token_counting::anthropic::normalize_count_tokens(body)?;
    let mut ctx = PipelineContext::new(canonical, token);
    ctx.native_wire = Some(Arc::new(wire));
    populate_claude_context(&mut ctx, &headers, query_params, &state)?;

    let value = pipeline_token_counting::run(ctx, TokenCountProtocol::Anthropic, &state).await?;
    Ok(Json(value).into_response())
}

fn populate_claude_context(
    ctx: &mut PipelineContext,
    headers: &HeaderMap,
    query_params: HashMap<String, String>,
    state: &AppState,
) -> Result<(), GatewayError> {
    apply_public_request_headers(
        ctx,
        headers,
        &state.config,
        state.console_auth.as_ref(),
        &["anthropic-version", "anthropic-beta"],
    )?;
    crate::http::request_headers::capture_vibe_affinity(ctx, headers);
    for name in crate::protocol::claude_wire::HEADERS {
        if let Some(value) = headers.get(*name).and_then(|v| v.to_str().ok()) {
            if !crate::protocol::claude_wire::valid(value)
                || headers.get_all(*name).iter().count() > 1
            {
                return Err(GatewayError::bad_request(
                    "Invalid or repeated Claude protocol header",
                ));
            }
            ctx.request_headers
                .insert((*name).to_owned(), value.to_owned());
        }
    }
    // DSH supplies a session label, not a Claude account/device identity.
    for alias in ["session_id", "session-id"] {
        if let Some(value) = headers.get(alias).and_then(|v| v.to_str().ok()) {
            if !crate::protocol::codex_wire::valid_header("session-id", value)
                || headers.get_all(alias).iter().count() > 1
                || ctx
                    .request_headers
                    .get("x-claude-code-session-id")
                    .is_some_and(|v| v != value)
            {
                return Err(GatewayError::bad_request(
                    "Invalid or conflicting Claude session label",
                ));
            }
            ctx.request_headers
                .insert("x-claude-code-session-id".to_owned(), value.to_owned());
        }
    }

    // Forward ?beta=<value> as the `anthropic-beta` request header so that
    // the upstream header builder can pick it up.  If the header was already
    // set from the original request, the query param value is appended
    // (comma-separated) rather than replaced.
    ctx.query_params = query_params;
    if let Some(beta_value) = ctx
        .query_params
        .get("beta")
        .filter(|v| !matches!(v.as_str(), "true" | "false"))
    {
        let existing = ctx.request_headers.get("anthropic-beta").cloned();
        let merged = match existing {
            Some(prev) if !prev.is_empty() => format!("{},{}", prev, beta_value),
            _ => beta_value.clone(),
        };
        ctx.request_headers
            .insert("anthropic-beta".to_string(), merged);
    }
    Ok(())
}
