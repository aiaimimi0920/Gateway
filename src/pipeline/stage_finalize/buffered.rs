//! Buffered-response usage, finalization and successful credential affinity.

use super::*;

/// Run post-response finalization.
///
/// For JSON responses: parse usage, enqueue usage report, store in cache.
/// For streaming (SSE) responses: pass `None` — metrics are captured by the
/// TrackedStream callback when the stream ends.
///
/// `json_body` is `Some` for buffered responses, `None` for streaming.
pub async fn run(json_body: Option<&Value>, ctx: &PipelineContext, state: &Arc<AppState>) {
    match json_body {
        None => {
            // Streaming: the TrackedStream callback handles metrics on completion.
            debug!(req_id = %ctx.req_id, "streaming response; finalize is no-op");
        }
        Some(body) => {
            finalize_json(body, ctx, state).await;
        }
    }
}

pub async fn run_non_json_success(ctx: &PipelineContext, state: &Arc<AppState>) {
    settle_pre_deducted_quota(ctx, state, ctx.quota_pre_deducted_tokens).await;
    finalize_request_audit(
        ctx,
        "completed",
        Some(200),
        None,
        None,
        Some(build_route_trace_from_ctx(ctx, None)),
        None,
        state,
    )
    .await;
}

async fn finalize_json(body: &Value, ctx: &PipelineContext, state: &Arc<AppState>) {
    crate::model_availability::buffered(state, ctx, body).await;
    let session = match &ctx.session {
        Some(s) => s,
        None => {
            debug!(req_id = %ctx.req_id, "no session; skipping usage report");
            record_credential_model_success(ctx, state).await;
            return;
        }
    };

    // Extract usage from response body (OpenAI and Anthropic shapes).
    let usage = ctx.observed_usage.clone().unwrap_or_else(|| {
        extract_endpoint_usage(body, &ctx.selected_adapter, ctx.canonical_req.endpoint_kind)
    });
    if let Some(trace) = crate::debug_audit::current() {
        trace.event(
            "settlement_usage",
            serde_json::json!(usage),
            bytes::Bytes::new(),
        );
    }
    crate::cash_billing::finalization::success(ctx, usage.clone(), state).await;
    let prompt_tokens = usage.as_ref().map(|value| value.prompt_tokens).unwrap_or(0);
    let completion_tokens = usage
        .as_ref()
        .map(|value| value.completion_tokens)
        .unwrap_or(0);
    let total_tokens = usage.as_ref().map(|value| value.total_tokens).unwrap_or(0);
    let cache_creation_input_tokens = usage
        .as_ref()
        .and_then(|value| value.cache_creation_input_tokens);
    let cache_read_input_tokens = usage
        .as_ref()
        .and_then(|value| value.cache_read_input_tokens);

    // Build usage report.
    let latency_ms = ctx.started_at.elapsed().as_millis() as u64;

    // Prefer resolved model from ctx (set by stage_send), fall back to response body.
    let model = ctx
        .resolved_model
        .clone()
        .or_else(|| {
            body.get("model")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "unknown".to_string());

    // Use real provider info from ctx.
    let provider = ctx
        .selected_adapter
        .clone()
        .unwrap_or_else(|| "unknown".to_string());

    let report = UsageReport {
        request_id: ctx.req_id.to_string(),
        credential_id: ctx
            .credential_ref
            .clone()
            .unwrap_or_else(|| "unknown".to_string()),
        project_id: session.project_id.clone(),
        user_id: session
            .user_id
            .clone()
            .unwrap_or_else(|| "anonymous".to_string()),
        model,
        provider,
        prompt_tokens,
        completion_tokens,
        total_tokens,
        cache_creation_input_tokens,
        cache_read_input_tokens,
        request_started_at: format_instant_as_iso(&ctx.started_at),
        request_completed_at: format_now_as_iso(),
        latency_ms,
        success: true,
        error_code: None,
    };

    if let Err(e) = publish_usage(state, &report).await {
        warn!(req_id = %ctx.req_id, error = %e, "failed to enqueue usage report");
    } else {
        debug!(req_id = %ctx.req_id, total_tokens, "usage report enqueued");
    }

    finalize_request_audit_success(ctx, body, usage.clone(), state).await;
    record_credential_model_success(ctx, state).await;
    if let Some(provider) = ctx.selected_provider_id.as_deref() {
        state.lifecycle.smart_routing.outcome(
            provider,
            ctx.canonical_req
                .requested_model
                .as_deref()
                .unwrap_or_default(),
            true,
        );
    }

    let actual_total_tokens = usage
        .as_ref()
        .map(|value| value.total_tokens)
        .unwrap_or(ctx.quota_pre_deducted_tokens);
    settle_pre_deducted_quota(ctx, state, actual_total_tokens).await;

    let implicit_scope = if ctx.canonical_req.explicit_session_key.is_none() {
        crate::pipeline::stage_route::smart::session_scope(ctx)
    } else {
        None
    };
    affinity::SuccessAffinity {
        provider: ctx.selected_provider_id.as_deref(),
        model: ctx
            .canonical_req
            .requested_model
            .as_deref()
            .or(ctx.resolved_model.as_deref()),
        session: ctx
            .canonical_req
            .explicit_session_key
            .as_deref()
            .or(implicit_scope.as_deref()),
        user: ctx.neuro_user_id.as_deref().or(session.user_id.as_deref()),
        access_key: ctx.requesting_access_key_id.as_deref(),
        source_key: ctx.source_access_key_id.as_deref(),
        platform: ctx.selected_platform_access_id.as_deref(),
        credential: ctx.selected_real_credential_ref.as_deref(),
    }
    .record(state)
    .await;
}

/// Extract normalized upstream usage from a response body.
///
/// Supports both OpenAI (`usage.prompt_tokens / completion_tokens / total_tokens`)
/// and Anthropic (`usage.input_tokens / output_tokens`) shapes.
pub(super) fn extract_usage(body: &Value, provider: &Option<String>) -> Option<TokenUsage> {
    let provider_name = provider
        .as_deref()
        .map(normalize_provider_name)
        .unwrap_or("openai");
    parse_upstream_usage(body, provider_name)
}

fn extract_endpoint_usage(
    body: &Value,
    provider: &Option<String>,
    endpoint: crate::protocol::canonical::EndpointKind,
) -> Option<TokenUsage> {
    // Preserve previously recognized aliases/totals before adding the input-only embedding shape.
    extract_usage(body, provider).or_else(|| {
        (endpoint == crate::protocol::canonical::EndpointKind::Embeddings)
            .then(|| crate::protocol::openai::parse_embeddings_usage(body))
            .flatten()
    })
}

fn normalize_provider_name(provider: &str) -> &str {
    if provider.contains("anthropic") {
        "anthropic"
    } else {
        "openai"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::canonical::EndpointKind;
    use serde_json::json;

    #[test]
    fn embeddings_usage_preserves_legacy_aliases_and_inferred_totals() {
        for body in [
            json!({"usage":{"prompt_tokens":2,"completion_tokens":0}}),
            json!({"usage":{"input_tokens":2,"output_tokens":0,"total_tokens":2}}),
        ] {
            let usage = extract_endpoint_usage(&body, &None, EndpointKind::Embeddings).unwrap();
            assert_eq!(
                (
                    usage.prompt_tokens,
                    usage.completion_tokens,
                    usage.total_tokens
                ),
                (2, 0, 2)
            );
        }
    }

    #[test]
    fn embeddings_input_only_usage_is_not_a_chat_fallback() {
        let body = json!({"usage":{"prompt_tokens":2,"total_tokens":2}});
        assert!(extract_endpoint_usage(&body, &None, EndpointKind::ChatCompletions).is_none());
        assert_eq!(
            extract_endpoint_usage(&body, &None, EndpointKind::Embeddings)
                .unwrap()
                .total_tokens,
            2
        );
    }
}
