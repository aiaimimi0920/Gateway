//! Cross-model fallback helpers for `stage_send`: hop-boundary error promotion,
//! `RequestBudget` hop slot grants, and caller-visible `model` projection on
//! JSON and SSE streaming responses when `candidate.model_fallback_hop > 0`.

use super::*;
use crate::protocol::{
    canonical::{CanonicalRelayRequest, EndpointKind},
    stream_decode::{BoundedSseDecoder, DecodeStep, MAX_TRANSLATED_SSE_FRAME_BYTES},
    stream_error::ProtocolStreamError,
};
use bytes::Bytes;
use futures::{stream, Stream, StreamExt};
use serde_json::Value;

#[derive(Default)]
pub(super) struct HopBudget {
    origin: Option<(u8, GatewayError)>,
    skip_through_hop: Option<u8>,
    capability_rejected_providers: std::collections::HashSet<(u8, String)>,
}

impl HopBudget {
    pub(super) fn advance_or_abort_attempt(
        &mut self,
        ctx: &PipelineContext,
        candidates: &[crate::routing::candidate::RouteCandidate],
        candidate_index: usize,
        sent: bool,
        err: AttemptError,
    ) -> Result<GatewayError, GatewayError> {
        if sent && ctx.request_budget.native_modes().is_some() {
            let (AttemptError::Next(error) | AttemptError::Stop(error)) = err;
            return Err(error);
        }
        let error = match err {
            AttemptError::Next(error) => error,
            AttemptError::Stop(error)
                if sent
                    && error.request_budget_stop_reason().is_none()
                    && error.http_status == Some(404)
                    && error.code.as_deref() == Some("model_not_found")
                    && next_fallback_hop_after(candidates, candidate_index).is_some() =>
            {
                self.skip_through_hop = Some(candidates[candidate_index].model_fallback_hop);
                error
            }
            AttemptError::Stop(error) => return Err(error),
        };
        if sent {
            ctx.request_budget.allow_rejected_candidate_fallback(&error);
            self.record(ctx, candidates, candidate_index, &error);
        }
        Ok(error)
    }

    pub(super) fn record(
        &mut self,
        ctx: &PipelineContext,
        candidates: &[crate::routing::candidate::RouteCandidate],
        candidate_index: usize,
        error: &GatewayError,
    ) {
        let Some(candidate) = candidates.get(candidate_index) else {
            return;
        };
        let hop = candidate.model_fallback_hop;
        self.origin = Some((hop, error.clone()));
        if crate::error::is_provider_capability_unsupported(error) {
            crate::routing::capability_memo::remember(
                &candidate.provider_account_id,
                candidate_model_key(ctx, candidate),
                &ctx.canonical_req,
            );
            if has_later_alternative_provider(ctx, candidates, candidate_index) {
                self.capability_rejected_providers
                    .insert((hop, candidate.provider_account_id.clone()));
            }
        }
    }

    pub(super) fn enter(
        &self,
        ctx: &mut PipelineContext,
        candidates: &[crate::routing::candidate::RouteCandidate],
        index: usize,
    ) -> Result<bool, GatewayError> {
        let candidate = &candidates[index];
        if self
            .skip_through_hop
            .is_some_and(|hop| candidate.model_fallback_hop <= hop)
        {
            return Ok(false);
        }
        if self.capability_rejected_providers.iter().any(|(hop, id)| {
            *hop == candidate.model_fallback_hop
                && ctx
                    .provider_identities
                    .same(id, &candidate.provider_account_id)
        }) {
            return Ok(false);
        }
        if crate::routing::capability_memo::is_rejected(
            &candidate.provider_account_id,
            candidate_model_key(ctx, candidate),
            &ctx.canonical_req,
        ) && has_later_unmemorized_candidate(ctx, candidates, index, self)
        {
            // A learned refusal is not authorization to choose a different account.
            if ctx.unsent_fallback_origin.is_none() {
                ctx.unsent_fallback_origin = Some(candidate.provider_account_id.clone());
            }
            return Ok(false);
        }
        if let Some((origin, error)) = &self.origin {
            let hop = candidate.model_fallback_hop;
            if hop > *origin {
                ctx.request_budget
                    .allow_model_fallback_hop(&ctx.canonical_req, hop, error);
            } else if ctx.request_budget.remaining_attempts() == 0
                && next_fallback_hop_after(candidates, index).is_some()
            {
                // An exhausted check latches a terminal stop: skip without consuming
                // the later model's slot before any candidate in that hop is eligible.
                return Ok(false);
            }
        }
        ctx.request_budget.check()?;
        Ok(true)
    }
}

fn candidate_model_key<'a>(
    ctx: &'a PipelineContext,
    candidate: &'a crate::routing::candidate::RouteCandidate,
) -> &'a str {
    candidate
        .upstream_model
        .as_deref()
        .filter(|value| !value.is_empty())
        .or(ctx.canonical_req.requested_model.as_deref())
        .unwrap_or_default()
}

pub(super) fn candidate_send_authorized(
    ctx: &PipelineContext,
    cand: &crate::routing::candidate::RouteCandidate,
) -> bool {
    ctx.provider_allowed_for_send(&cand.provider_account_id)
        && (!ctx.crosses_fallback_boundary(&cand.provider_account_id)
            || ctx.provider_explicitly_allowed_for_send(&cand.provider_account_id)
            || ctx.fallback_provider_authorized_in_hop(
                &cand.provider_account_id,
                cand.model_fallback_hop,
            ))
}

fn substitute_send_authorized(
    ctx: &PipelineContext,
    origin: &crate::routing::candidate::RouteCandidate,
    target: &crate::routing::candidate::RouteCandidate,
) -> bool {
    candidate_send_authorized(ctx, target)
        && (ctx
            .provider_identities
            .same(&origin.provider_account_id, &target.provider_account_id)
            || ctx.provider_explicitly_allowed_for_send(&target.provider_account_id)
            || ctx.fallback_provider_authorized_in_hop(
                &target.provider_account_id,
                target.model_fallback_hop,
            ))
}

fn has_later_alternative_provider(
    ctx: &PipelineContext,
    candidates: &[crate::routing::candidate::RouteCandidate],
    candidate_index: usize,
) -> bool {
    let Some(origin) = candidates.get(candidate_index) else {
        return false;
    };
    candidates[candidate_index + 1..].iter().any(|cand| {
        let different_target = cand.model_fallback_hop > origin.model_fallback_hop
            || !ctx
                .provider_identities
                .same(&cand.provider_account_id, &origin.provider_account_id);
        different_target && candidate_send_authorized(ctx, cand)
    })
}

fn has_later_unmemorized_candidate(
    ctx: &PipelineContext,
    candidates: &[crate::routing::candidate::RouteCandidate],
    candidate_index: usize,
    hop_budget: &HopBudget,
) -> bool {
    candidates[candidate_index + 1..].iter().any(|cand| {
        substitute_send_authorized(ctx, &candidates[candidate_index], cand)
            && !hop_budget
                .capability_rejected_providers
                .iter()
                .any(|(hop, id)| {
                    *hop == cand.model_fallback_hop
                        && ctx.provider_identities.same(id, &cand.provider_account_id)
                })
            && !crate::routing::capability_memo::is_rejected(
                &cand.provider_account_id,
                candidate_model_key(ctx, cand),
                &ctx.canonical_req,
            )
    })
}

fn next_fallback_hop_after(
    candidates: &[crate::routing::candidate::RouteCandidate],
    candidate_index: usize,
) -> Option<u8> {
    let current_hop = candidates.get(candidate_index)?.model_fallback_hop;
    candidates[candidate_index + 1..]
        .iter()
        .map(|cand| cand.model_fallback_hop)
        .find(|&hop| hop > current_hop)
}

pub(super) fn resolve_exhausted_candidates_error(
    ctx: &PipelineContext,
    rejected_fallback: bool,
    rejected_by_policy: bool,
    rate_limit_rejections: ProviderRateLimitRejections,
    last_error: Option<GatewayError>,
) -> GatewayError {
    if rejected_fallback {
        return GatewayError::service_unavailable(
            "cross-provider fallback requires an explicit provider-account allowlist",
        )
        .with_code("provider_fallback_not_authorized");
    }
    if rejected_by_policy && ctx.route_attempt_count() == 0 {
        let mut error =
            GatewayError::bad_request("no provider candidate is authorized by route policy")
                .with_code("provider_not_authorized");
        error.http_status = Some(403);
        return error;
    }
    rate_limit_rejections
        .resolve_terminal_error(last_error)
        .unwrap_or_else(|| GatewayError::server_error("all provider candidates exhausted"))
}

pub(super) fn project_json_reply_model(
    candidate: &crate::routing::candidate::RouteCandidate,
    req: &CanonicalRelayRequest,
    resolved_model: &str,
    json_resp: &mut Value,
) {
    if candidate.model_fallback_hop == 0 {
        return;
    }
    let reply = pack::caller_visible_reply_model(req, resolved_model);
    if let Some(obj) = json_resp.as_object_mut() {
        if obj.get("model").is_some_and(Value::is_string) {
            obj.insert("model".to_owned(), Value::String(reply.clone()));
        }
        if let Some(resp_obj) = obj.get_mut("response").and_then(Value::as_object_mut) {
            if resp_obj.get("model").is_some_and(Value::is_string) {
                resp_obj.insert("model".to_owned(), Value::String(reply));
            }
        }
    }
}

pub(super) fn project_stream_reply_model(
    candidate: &crate::routing::candidate::RouteCandidate,
    endpoint_kind: EndpointKind,
    reply_model: &str,
    byte_stream: ByteStream,
) -> ByteStream {
    if candidate.model_fallback_hop == 0 || reply_model.is_empty() {
        return byte_stream;
    }
    match endpoint_kind {
        EndpointKind::ChatCompletions | EndpointKind::Completions => {
            Box::pin(crate::protocol::openai::chat_stream_model::project(
                byte_stream,
                reply_model.to_owned(),
            ))
        }
        EndpointKind::Messages | EndpointKind::Responses => Box::pin(project_structured_sse_model(
            byte_stream,
            endpoint_kind,
            reply_model.to_owned(),
        )),
        _ => byte_stream,
    }
}

fn project_structured_sse_model<S, E>(
    inner: S,
    endpoint_kind: EndpointKind,
    reply_model: String,
) -> impl Stream<Item = Result<Bytes, E>> + Send
where
    S: Stream<Item = Result<Bytes, E>> + Send + 'static,
    E: From<ProtocolStreamError> + Send + 'static,
{
    let decoder =
        BoundedSseDecoder::new_strict(MAX_TRANSLATED_SSE_FRAME_BYTES).with_passthrough_fields();
    stream::try_unfold(
        (Box::pin(inner), decoder, endpoint_kind, reply_model, 0u8),
        |mut state| async move {
            loop {
                match state.1.decode_next() {
                    DecodeStep::Frame(frame) => {
                        let (fields, has_data) = state
                            .1
                            .take_passthrough_fields()
                            .expect("projection decoder preserves framing fields");
                        return Ok(Some((
                            rewrite_sse_frame(fields, has_data, frame.data, state.2, &state.3),
                            state,
                        )));
                    }
                    DecodeStep::Error(error) => return Err(error.into()),
                    DecodeStep::NeedInput => {}
                }
                match state.0.next().await {
                    Some(bytes) => state.1.push_chunk(bytes?),
                    None => {
                        state.1.finish_strict()?;
                        return Ok(None);
                    }
                }
                state.4 = state.4.wrapping_add(1);
                if state.4 == 32 {
                    state.4 = 0;
                    tokio::task::yield_now().await;
                }
            }
        },
    )
}

fn rewrite_sse_frame(
    mut fields: String,
    has_data: bool,
    mut data: String,
    endpoint_kind: EndpointKind,
    reply_model: &str,
) -> Bytes {
    if has_data {
        if let Ok(mut value) = serde_json::from_str::<Value>(&data) {
            let mut changed = false;
            if let Some(obj) = value.as_object_mut() {
                if endpoint_kind == EndpointKind::Messages {
                    if let Some(msg) = obj.get_mut("message").and_then(Value::as_object_mut) {
                        if msg.get("model").is_some_and(Value::is_string) {
                            msg.insert("model".to_owned(), Value::String(reply_model.to_owned()));
                            changed = true;
                        }
                    }
                } else if endpoint_kind == EndpointKind::Responses {
                    if obj.get("model").is_some_and(Value::is_string) {
                        obj.insert("model".to_owned(), Value::String(reply_model.to_owned()));
                        changed = true;
                    }
                    if let Some(resp) = obj.get_mut("response").and_then(Value::as_object_mut) {
                        if resp.get("model").is_some_and(Value::is_string) {
                            resp.insert("model".to_owned(), Value::String(reply_model.to_owned()));
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                data = value.to_string();
            }
        }
        for line in data.split('\n') {
            fields.push_str("data: ");
            fields.push_str(line);
            fields.push('\n');
        }
    }
    fields.push('\n');
    Bytes::from(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fallback_stream_and_json_projection_preserve_caller_requested_model() {
        let req = CanonicalRelayRequest {
            protocol_family: crate::protocol::canonical::ProtocolFamily::OpenAi,
            endpoint_kind: EndpointKind::Responses,
            requested_model: Some("gpt-6.1-sol".to_owned()),
            stream: true,
            messages: Vec::new(),
            tools: Vec::new(),
            tool_choice: None,
            reasoning: None,
            metadata: None,
            raw_body: serde_json::json!({"model": "gpt-6.1-sol"}),
            previous_response_id: None,
            explicit_session_key: None,
            extra: Default::default(),
        };
        let mut cand = super::super::tests::make_test_candidate_for_fallback(1);

        // 1. JSON Responses body projection
        let mut json_body = serde_json::json!({
            "id": "resp_1",
            "model": "gpt-5.4",
            "response": { "model": "gpt-5.4" }
        });
        project_json_reply_model(&cand, &req, "gpt-5.4", &mut json_body);
        assert_eq!(json_body["model"], "gpt-6.1-sol");
        assert_eq!(json_body["response"]["model"], "gpt-6.1-sol");

        // 2. Responses SSE stream projection
        let sse_in = Bytes::from_static(
            b"event: response.created\ndata: {\"type\":\"response.created\",\"response\":{\"id\":\"r1\",\"model\":\"gpt-5.4\"}}\n\n",
        );
        let projected = project_stream_reply_model(
            &cand,
            EndpointKind::Responses,
            "gpt-6.1-sol",
            Box::pin(stream::iter(vec![Ok(sse_in)])),
        )
        .collect::<Vec<_>>()
        .await;
        let frame_str = std::str::from_utf8(projected[0].as_ref().unwrap()).unwrap();
        assert!(frame_str.contains("\"model\":\"gpt-6.1-sol\""));
        assert!(!frame_str.contains("gpt-5.4"));

        // 3. Anthropic Messages SSE stream projection
        let msg_in = Bytes::from_static(
            b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"m1\",\"model\":\"claude-sonnet-4-6\"}}\n\n",
        );
        let msg_projected = project_stream_reply_model(
            &cand,
            EndpointKind::Messages,
            "claude-opus-4-6",
            Box::pin(stream::iter(vec![Ok(msg_in)])),
        )
        .collect::<Vec<_>>()
        .await;
        let msg_str = std::str::from_utf8(msg_projected[0].as_ref().unwrap()).unwrap();
        assert!(msg_str.contains("\"model\":\"claude-opus-4-6\""));

        // 4. Hop 0 leaves stream untouched
        cand.model_fallback_hop = 0;
        let passthrough = project_stream_reply_model(
            &cand,
            EndpointKind::Responses,
            "gpt-6.1-sol",
            Box::pin(stream::iter(vec![Ok(Bytes::from_static(
                b"data: {\"model\":\"gpt-5.4-turbo-snapshot\"}\n\n",
            ))])),
        )
        .collect::<Vec<_>>()
        .await;
        let raw_str = std::str::from_utf8(passthrough[0].as_ref().unwrap()).unwrap();
        assert!(raw_str.contains("gpt-5.4-turbo-snapshot"));
    }
}
