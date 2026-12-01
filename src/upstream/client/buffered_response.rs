//! Buffered response wire dispatch after successful HTTP admission.
use super::*;
pub(super) async fn read(
    response: rquest::Response,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
    provider: &str,
    opencode_renames: Option<(
        crate::protocol::opencode::free_tier::Wire,
        crate::protocol::opencode::free_tier::ToolRenames,
    )>,
) -> Result<CanonicalRelayResponse, GatewayError> {
    if crate::protocol::luma_inference::owns_payload(payload) {
        return crate::protocol::luma_inference::read_response(response).await;
    }
    if crate::protocol::sensenova::native_messages::selected(payload, req.endpoint_kind) {
        let body = crate::protocol::sensenova::native_messages::read(response).await?;
        return crate::protocol::anthropic::unpack_anthropic_response(&body);
    }
    if crate::protocol::sensenova::native_responses::selected(payload, req.endpoint_kind) {
        let body = crate::protocol::sensenova::native_responses::read(response).await?;
        return responses::unpack_responses_response(&body);
    }
    if crate::protocol::sensenova::owns_payload(payload) {
        return crate::protocol::sensenova::read_response(response).await;
    }
    if crate::protocol::amd_radeon::messages::selected(payload, req.endpoint_kind) {
        let body = crate::protocol::amd_radeon::messages::read(response).await?;
        return crate::protocol::anthropic::unpack_anthropic_response(&body);
    }
    if crate::protocol::amd_radeon::owns_payload(payload) {
        return crate::protocol::amd_radeon::read_response(response).await;
    }
    if crate::protocol::opencode::owns_payload(payload) {
        // 免费层把调用方工具改写成线上别名；这里用本请求的映射还原。
        let renames = opencode_renames;
        if crate::protocol::opencode::messages::selected(payload, req.endpoint_kind) {
            let body = crate::protocol::opencode::messages::read(response).await?;
            let body = crate::protocol::opencode::restore_free_tier_value(
                body,
                crate::protocol::opencode::free_tier::Wire::Messages,
                renames,
            );
            return crate::protocol::anthropic::unpack_anthropic_response(&body);
        }
        if crate::protocol::opencode::responses::selected(payload, req.endpoint_kind) {
            let body = crate::protocol::opencode::responses::read(response).await?;
            let body = crate::protocol::opencode::restore_free_tier_value(
                body,
                crate::protocol::opencode::free_tier::Wire::Responses,
                renames,
            );
            return responses::unpack_responses_response(&body);
        }
        let response = crate::protocol::opencode::read_response(response).await?;
        return Ok(crate::protocol::opencode::restore_free_tier_canonical(
            response,
            crate::protocol::opencode::free_tier::Wire::Chat,
            renames,
        ));
    }
    if crate::protocol::qwen::workspace_api::owns_payload(payload) {
        // The workspace product always speaks Chat, independently of the caller's endpoint.
        return crate::protocol::qwen::workspace_response::read(response).await;
    }

    let body: Value = if crate::protocol::minimax::owns_payload(payload) {
        crate::protocol::minimax::read_json(response).await?
    } else {
        response
            .json()
            .await
            .map_err(|e| classify_network_error(&e, Some(provider)))?
    };

    crate::protocol::minimax::validate_json_response(payload, &body)?;
    match payload.adapter.as_str() {
        "dashscope_compatible" | "dashscope_multimodal_compatible" => {
            crate::protocol::dashscope::response::unpack(&body, model)
        }
        "anthropic_compatible" if anthropic_messages_upstream::owns_payload(payload) => {
            anthropic_messages_upstream::unpack_response(&body)
                .or_else(|_| accio::unpack_accio_response(&body))
        }
        "bedrock_converse_compatible" => bedrock_converse_common::unpack_response(&body)
            .or_else(|_| openai::unpack_openai_response(&body))
            .or_else(|_| responses::unpack_responses_response(&body)),
        "cohere_compatible" => cohere_chat_common::unpack_response(&body)
            .or_else(|_| openai::unpack_openai_response(&body))
            .or_else(|_| responses::unpack_responses_response(&body)),
        _ if req.endpoint_kind == EndpointKind::Responses => {
            responses::unpack_responses_response(&body)
                .or_else(|_| openai::unpack_openai_response(&body))
                .or_else(|_| accio::unpack_accio_response(&body))
        }
        _ => openai::unpack_openai_response(&body)
            .or_else(|_| responses::unpack_responses_response(&body))
            .or_else(|_| accio::unpack_accio_response(&body)),
    }
}
