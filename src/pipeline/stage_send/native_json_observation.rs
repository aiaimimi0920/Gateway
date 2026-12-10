//! Usage and completion semantics observation for native JSON passthrough responses.
use super::*;

pub(super) fn observe(
    ctx: &mut PipelineContext,
    payload: &crate::routing::candidate::ProviderAccountPayload,
    canonical_req: &crate::protocol::canonical::CanonicalRelayRequest,
    model: &str,
    json_resp: &serde_json::Value,
    sensenova_native: bool,
    amd_radeon_native: bool,
    sap_responses: bool,
    native_text: bool,
) {
    if payload.adapter == crate::protocol::dots::ADAPTER
        && crate::protocol::dots::images::selected(canonical_req.endpoint_kind)
    {
        ctx.observed_usage = Some(crate::upstream::dots_images::usage(json_resp));
        ctx.canonical_completion_semantics = Some("completed".into());
    } else if crate::protocol::commandcode::native_json::selected(payload, canonical_req) {
        let (usage, completion) = crate::protocol::commandcode::native_json::observe(
            json_resp,
            canonical_req.endpoint_kind,
        );
        ctx.observed_usage = Some(usage);
        ctx.canonical_completion_semantics = Some(completion.into());
    } else if sensenova_native
        || amd_radeon_native
        || crate::protocol::opencode::native_selected(payload, canonical_req.endpoint_kind)
        || sap_responses
    {
        let (usage, completion) = match canonical_req.endpoint_kind {
            EndpointKind::ChatCompletions
                if crate::protocol::opencode::native_selected(
                    payload,
                    canonical_req.endpoint_kind,
                ) =>
            {
                crate::protocol::opencode::chat::observe(json_resp)
            }
            EndpointKind::ChatCompletions if amd_radeon_native => {
                crate::protocol::amd_radeon::chat::observe(json_resp)
            }
            EndpointKind::ChatCompletions => {
                crate::protocol::sensenova::chat_reasoning::observe(json_resp)
            }
            EndpointKind::Responses => {
                crate::protocol::responses::native_admission::observe(json_resp)
            }
            _ => crate::protocol::anthropic::native_admission::observe(json_resp),
        };
        ctx.observed_usage = Some(usage);
        ctx.canonical_completion_semantics = Some(completion.into());
    } else if native_text {
        let observed = if crate::protocol::dashscope::is_dashscope(canonical_req) {
            crate::protocol::dashscope::response::observe_native(json_resp, model)
        } else {
            match canonical_req.endpoint_kind {
                EndpointKind::Messages => {
                    crate::protocol::anthropic::unpack_anthropic_response(json_resp)
                }
                EndpointKind::Responses => {
                    crate::protocol::responses::unpack_responses_response(json_resp)
                }
                _ => crate::protocol::openai::unpack_openai_response(json_resp),
            }
        };
        if let Ok(observed) = observed {
            ctx.observed_usage = if payload.adapter == crate::protocol::dots::ADAPTER {
                Some(observed.usage.clone())
            } else {
                observed.usage.clone().map(Some)
            };
            ctx.canonical_completion_semantics =
                infer_canonical_completion_semantics(canonical_req, &observed).map(str::to_string);
        }
    }
}
