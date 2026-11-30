//! Final CLI-identity header framing, Responses cache-key alignment, and SSE completion guards.
use super::*;
use std::{collections::HashMap, pin::Pin};

type BoxByteStream<E> = Pin<Box<dyn futures::Stream<Item = Result<bytes::Bytes, E>> + Send>>;

/// Resolve the OpenCode CLI identity once, frame the headers, and return a body-aligned plan
/// when the Responses cache key differs from the CLI rule. Non-OpenCode payloads are untouched.
pub fn finalize(
    payload: &ProviderAccountPayload,
    plan: &RequestPlan,
    headers: &mut rquest::header::HeaderMap,
    context: Option<&HashMap<String, String>>,
) -> Result<Option<RequestPlan>, GatewayError> {
    if !owns_payload(payload) {
        return Ok(None);
    }
    validate_plan(payload, plan)?;
    let identity = cli_identity::Identity::resolve(plan, context);
    cli_identity::apply(headers, &identity, plan.response_kind, &payload.api_key)?;
    let body = plan.body.as_ref().ok_or_else(invalid)?;
    let aligned = cli_identity::align_body(plan.response_kind, &identity, body);

    // 免费层（anonymous public tier）：上游门禁只放行官方 CLI 形状。这里覆写
    // 鉴权与 project 头，并把 body 改写成官方提示词/工具清单/流式形状，否则
    // 免费模型会被 401/403 拒绝（见 docs/providers/opencode.md）。
    if matches!(super::product(payload), Some(super::Product::Free)) {
        free_tier::override_anonymous(headers, plan.response_kind, &free_tier::fresh_project_id());
        let mut rewritten = aligned.unwrap_or_else(|| body.clone());
        let model = rewritten
            .get("model")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        free_tier::apply(plan.response_kind, &mut rewritten, &model);
        return Ok(Some(RequestPlan {
            method: plan.method.clone(),
            url: plan.url.clone(),
            query: plan.query.clone(),
            body: Some(rewritten),
            response_kind: plan.response_kind,
        }));
    }

    Ok(aligned.map(|body| RequestPlan {
        method: plan.method.clone(),
        url: plan.url.clone(),
        query: plan.query.clone(),
        body: Some(body),
        response_kind: plan.response_kind,
    }))
}

pub(crate) fn guard_stream<E>(
    payload: &ProviderAccountPayload,
    endpoint: EndpointKind,
    stream: BoxByteStream<E>,
    reply_model: &str,
) -> BoxByteStream<E>
where
    E: From<crate::protocol::stream_error::ProtocolStreamError> + Send + 'static,
{
    if messages::selected(payload, endpoint) {
        Box::pin(crate::protocol::anthropic::native_stream::guard(
            stream,
            reply_model.to_owned(),
            messages::stream_error,
            false,
        ))
    } else if responses::selected(payload, endpoint) {
        Box::pin(responses::guard(stream, reply_model.to_owned()))
    } else if owns_payload(payload) {
        Box::pin(
            crate::protocol::openai::chat_stream::require_completion_with_reply_model(
                stream,
                stream_error,
                reply_model.to_owned(),
            ),
        )
    } else {
        stream
    }
}
