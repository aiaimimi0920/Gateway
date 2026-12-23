//! Candidate tool bridge and prompt-cache telemetry ownership.
use super::*;
use crate::protocol::canonical::CanonicalRelayRequest;

/// One per candidate round. Native requests stay in ctx unchanged, so they need no
/// second copy across admission, upstream headers and stream preflight. All in-place
/// canonical rewrites during dispatch must save the pre-round input here first.
pub(super) struct RecoveryInput {
    enabled: bool,
    original: Option<Box<CanonicalRelayRequest>>,
}

impl RecoveryInput {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            original: None,
        }
    }

    fn before_rewrite(&mut self, req: &CanonicalRelayRequest) {
        if self.enabled {
            self.original.get_or_insert_with(|| Box::new(req.clone()));
        }
    }

    pub(super) fn restore(self, ctx: &mut PipelineContext) {
        if let Some(original) = self.original {
            ctx.canonical_req = *original;
        }
    }
}

pub(super) fn prepare_candidate_tools_and_cache(
    ctx: &mut PipelineContext,
    adapter: &str,
    model: &str,
    text_only_tool_bridge: bool,
    has_tool_history: bool,
    tools_were_injected: bool,
    cached_messages_text: &mut Option<String>,
    recovery_input: &mut RecoveryInput,
) -> (
    Option<String>,
    Option<anthropic::request::CachedAnthropicPack>,
) {
    let will_mutate_messages = tools_were_injected || (text_only_tool_bridge && has_tool_history);
    if will_mutate_messages {
        recovery_input.before_rewrite(&ctx.canonical_req);
    }
    let original_messages_text = if ctx.canonical_req.tools.is_empty() {
        None
    } else if will_mutate_messages {
        Some(
            cached_messages_text
                .get_or_insert_with(|| ctx.canonical_req.messages_text())
                .clone(),
        )
    } else {
        cached_messages_text.clone()
    };

    if tools_were_injected {
        debug!(
            req_id = %ctx.req_id,
            model = %model,
            adapter = %adapter,
            "injecting XML tool definitions (model lacks native tool support)"
        );
        tool_inject::inject_tools(&mut ctx.canonical_req);
        ctx.tools_were_injected = true;
    } else if text_only_tool_bridge && has_tool_history {
        debug!(
            req_id = %ctx.req_id,
            model = %model,
            adapter = %adapter,
            "serializing historical tool transcript for text-only upstream bridge"
        );
        tool_inject::serialize_tool_history(&mut ctx.canonical_req);
    }

    let cached_anthropic_pack = match adapter {
        "anthropic_compatible" => {
            let (telemetry, cached) =
                anthropic::request::prepare_cached_pack(&ctx.canonical_req, model, ctx.stream);
            ctx.client_has_cache_control = telemetry.client_has_cache_control;
            ctx.auto_cache_applied = telemetry.auto_cache_applied;
            Some(cached)
        }
        "accio_compatible" => {
            let telemetry = accio::inspect_prompt_cache_telemetry(&ctx.canonical_req, model);
            ctx.client_has_cache_control = telemetry.client_has_cache_control;
            ctx.auto_cache_applied = telemetry.auto_cache_applied;
            None
        }
        _ => {
            ctx.client_has_cache_control = false;
            ctx.auto_cache_applied = false;
            None
        }
    };

    (original_messages_text, cached_anthropic_pack)
}

fn has_strict_tool_choice(req: &crate::protocol::canonical::CanonicalRelayRequest) -> bool {
    matches!(
        tool_choice::parse_tool_choice(req.tool_choice.as_ref()),
        Some(CanonicalToolChoice::Required | CanonicalToolChoice::Specific(_))
    )
}

pub(super) fn maybe_apply_xml_tool_response_bridge(
    req_id: &uuid::Uuid,
    canonical_resp: &mut crate::protocol::canonical::CanonicalRelayResponse,
    payload: &crate::routing::candidate::ProviderAccountPayload,
    original_tools: &[crate::protocol::canonical::CanonicalTool],
    original_tool_choice: Option<&serde_json::Value>,
    original_messages_text: Option<&str>,
    canonical_req: &crate::protocol::canonical::CanonicalRelayRequest,
    tools_were_injected: bool,
) -> bool {
    if original_tools.is_empty()
        || !canonical_resp.tool_calls.is_empty()
        || crate::protocol::dim_oauth::business::owns_payload(payload)
        || crate::protocol::nous_portal::business::owns_payload(payload)
        || crate::protocol::amd_radeon::owns_payload(payload)
        || crate::protocol::opencode::owns_payload(payload)
        || crate::protocol::together::owns_payload(payload)
        || crate::protocol::dots::owns_payload(payload)
    {
        return false;
    }

    let computed_messages_text;
    let messages_text = match original_messages_text {
        Some(text) => Some(text),
        None => {
            computed_messages_text = canonical_req.messages_text();
            Some(computed_messages_text.as_str())
        }
    };

    let parse_result = tool_inject::parse_tool_calls_from_text_with_context(
        &canonical_resp.text,
        original_tools,
        original_tool_choice,
        messages_text,
    );
    if !parse_result.had_tool_calls {
        return false;
    }

    debug!(
        req_id = %req_id,
        count = parse_result.tool_calls.len(),
        tools_were_injected,
        "promoted XML tool calls from upstream text response"
    );
    canonical_resp.text = parse_result.clean_text;
    canonical_resp.tool_calls = parse_result.tool_calls;
    canonical_resp.finish_reason = Some("tool_calls".to_string());
    true
}

pub(in crate::pipeline) fn use_text_only_tool_bridge(
    req: &crate::protocol::canonical::CanonicalRelayRequest,
    payload: &crate::routing::candidate::ProviderAccountPayload,
    model: &str,
) -> bool {
    // Typed products declare their wire; opaque model names cannot replace native function calls.
    !crate::protocol::dim_oauth::business::owns_payload(payload)
        && !crate::protocol::dots::owns_payload(payload)
        && !crate::protocol::nous_portal::business::owns_payload(payload)
        && !crate::protocol::agnes::owns_payload(payload)
        && !crate::protocol::together::owns_payload(payload)
        && !crate::protocol::zenmux::owns_payload(payload)
        && crate::protocol::workbuddy::region(payload).is_none()
        && !crate::protocol::amd_radeon::owns_payload(payload)
        && !crate::protocol::opencode::owns_payload(payload)
        && !crate::protocol::luma_inference::owns_payload(payload)
        && !crate::protocol::sensenova::owns_payload(payload)
        && !crate::protocol::commandcode::owns_payload(payload)
        && !crate::protocol::lobsterai::owns_payload(payload)
        && !crate::protocol::sap_aicore::owns_payload(payload)
        && !crate::protocol::quick_oauth::owns_payload(payload)
        && !crate::protocol::minimax::owns_payload(payload)
        && !crate::protocol::cloudflare_workers_ai::owns_payload(payload)
        && !crate::protocol::kilo_free::owns_payload(payload)
        && !crate::protocol::vercel_free::owns_payload(payload)
        && !crate::preset::is_mistral_official_payload(payload)
        && !payload.is_discovered_native(req)
        && (tool_inject::needs_tool_injection(model, &payload.adapter)
            || should_force_bridge_tool_injection(req, &payload.adapter))
}

fn should_force_bridge_tool_injection(
    req: &crate::protocol::canonical::CanonicalRelayRequest,
    adapter: &str,
) -> bool {
    if req.tools.is_empty() || adapter != "anthropic_compatible" || !has_strict_tool_choice(req) {
        return false;
    }

    matches!(
        (req.protocol_family, req.endpoint_kind),
        (
            ProtocolFamily::OpenAiRealtime,
            EndpointKind::ChatCompletions
        ) | (ProtocolFamily::OpenAi, EndpointKind::Responses)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn recovery_copies_only_before_first_tool_rewrite() {
        for (enabled, with_tools) in [(true, true), (true, false), (false, true)] {
            let mut body = json!({"model":"gpt-test", "stream":true, "input":[
                {"type":"compaction", "encrypted_content":"opaque-fixture"},
                {"type":"function_call", "name":"read", "call_id":"id", "arguments":"{}"},
                {"type":"function_call_output", "call_id":"id", "output":"result"}
            ]});
            if with_tools {
                body["tools"] =
                    json!([{"type":"function", "name":"read", "parameters":{"type":"object"}}]);
                body["tool_choice"] = json!("auto");
            }
            let req = responses::normalize_responses(body).unwrap();
            let original = serde_json::to_value(&req).unwrap();
            let mut ctx = PipelineContext::new(req, None);
            let mut input = RecoveryInput::new(enabled);
            let mut cached = None;
            let mut prepare =
                |ctx: &mut PipelineContext, input: &mut RecoveryInput, bridge, inject| {
                    prepare_candidate_tools_and_cache(
                        ctx,
                        "openai_compatible",
                        "gpt-test",
                        bridge,
                        true,
                        inject,
                        &mut cached,
                        input,
                    );
                };
            prepare(&mut ctx, &mut input, false, false);
            assert!(input.original.is_none());
            prepare(&mut ctx, &mut input, true, with_tools);
            assert_ne!(serde_json::to_value(&ctx.canonical_req).unwrap(), original);
            assert_eq!(input.original.is_some(), enabled);
            prepare(&mut ctx, &mut input, true, false);
            input.restore(&mut ctx);
            assert_eq!(
                serde_json::to_value(&ctx.canonical_req).unwrap() == original,
                enabled
            );
        }
    }

    #[test]
    fn dots_opaque_models_keep_native_function_tools() {
        let payload = serde_json::from_value(json!({
            "adapter":"dots_compatible","base_url":crate::protocol::dots::BASE_URL,
            "api_key":"synthetic","auth_mode":"dots_access_token"
        }))
        .unwrap();
        let req = crate::protocol::openai::normalize_chat_completions(json!({
            "model":"fixture-model","messages":[{"role":"user","content":"read"}],
            "tools":[{"type":"function","function":{"name":"read","parameters":{"type":"object"}}}]
        }))
        .unwrap();
        assert!(!use_text_only_tool_bridge(&req, &payload, "fixture-model"));
    }

    #[test]
    fn together_namespaced_models_keep_native_openai_tools() {
        let preset = crate::preset::together_openai_preset();
        let overrides = serde_json::from_value(json!({
            "base_url": crate::protocol::together::BASE,
            "api_key": "together-synthetic"
        }))
        .unwrap();
        let payload = crate::preset::compile_provider_account(&preset, &overrides);
        let req = crate::protocol::openai::normalize_chat_completions(json!({
            "model": "meta-llama/Llama-3.3-70B-Instruct-Turbo",
            "messages": [{"role": "user", "content": "hello"}],
            "tools": [{"type": "function", "function": {"name": "lookup", "parameters": {"type": "object"}}}]
        }))
        .unwrap();
        assert!(!use_text_only_tool_bridge(
            &req,
            &payload,
            "meta-llama/Llama-3.3-70B-Instruct-Turbo"
        ));
    }
}
