//! Final CLI-identity header framing, Responses cache-key alignment, and SSE completion guards.
use super::*;
use std::{collections::HashMap, pin::Pin};

type BoxByteStream<E> = Pin<Box<dyn futures::Stream<Item = Result<bytes::Bytes, E>> + Send>>;

/// Framed request plus the request-local tool rename table the response side needs.
#[derive(Debug, Default)]
pub(crate) struct Framed {
    pub(crate) plan: Option<RequestPlan>,
    /// 免费推理必须携带，空表表示禁止任何工具调用；只在本次协议执行中持有。
    pub(crate) renames: Option<free_tier::Renames>,
}

/// Resolve the OpenCode CLI identity once, frame the headers, and return the framed plan
/// plus any free-tier tool rename table. Non-OpenCode payloads are untouched.
pub fn finalize(
    payload: &ProviderAccountPayload,
    plan: &RequestPlan,
    headers: &mut rquest::header::HeaderMap,
    context: Option<&HashMap<String, String>>,
) -> Result<Framed, GatewayError> {
    if !owns_payload(payload) {
        return Ok(Framed::default());
    }
    validate_plan(payload, plan)?;
    let identity = cli_identity::Identity::resolve(plan, context);
    cli_identity::apply(headers, &identity, plan.response_kind, &payload.api_key)?;
    let body = plan.body.as_ref().ok_or_else(invalid)?;
    let aligned = cli_identity::align_body(plan.response_kind, &identity, body);
    let replan = |body: serde_json::Value| RequestPlan {
        method: plan.method.clone(),
        url: plan.url.clone(),
        query: plan.query.clone(),
        body: Some(body),
        response_kind: plan.response_kind,
    };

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
        let rewrite = free_tier::apply(plan.response_kind, &mut rewritten, &model)?;
        // 响应侧只按端点选择还原位置；Embeddings 不走免费层改写，映射不参与。
        let wire = match plan.response_kind {
            EndpointKind::Messages => free_tier::Wire::Messages,
            EndpointKind::Responses => free_tier::Wire::Responses,
            _ => free_tier::Wire::Chat,
        };
        return Ok(Framed {
            plan: Some(replan(rewritten)),
            renames: if plan.response_kind == EndpointKind::Embeddings {
                None
            } else {
                rewrite.renames(wire)
            },
        });
    }

    Ok(Framed {
        plan: aligned.map(replan),
        renames: None,
    })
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
