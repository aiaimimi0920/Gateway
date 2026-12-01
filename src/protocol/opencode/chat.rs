//! OpenCode Chat Completions response admission and usage extraction.
//! Supports both standard OpenAI `usage` fields and `usage.opencode.tokens` cache metrics.
use super::*;
use crate::protocol::{
    canonical::{CanonicalRelayResponse, TokenUsage},
    openai,
};
use serde_json::Value;

/// Preserve unchanged native Chat messages, including developer roles and block metadata.
/// A canonical policy edit always wins over the original wire copy.
pub(crate) fn plan(
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
    stream: bool,
) -> Result<RequestPlan, GatewayError> {
    validate_request(payload, req)?;
    let original = req
        .raw_body
        .get("messages")
        .map(|_| openai::normalize_chat_completions(req.raw_body.clone()))
        .transpose()?;
    let mut body = openai::pack_chat_with(req, model, stream, |req| {
        if original.as_ref().is_some_and(|old| {
            crate::protocol::native_text_request::equal(&req.messages, &old.messages)
        }) {
            return req.raw_body["messages"].as_array().unwrap().clone();
        }
        req.messages
            .iter()
            .map(openai::pack_openai_message)
            .collect()
    });
    crate::upstream::apply_request_profile_body(payload, req, model, &mut body);
    let prod = product(payload).ok_or_else(invalid)?;
    let plan = RequestPlan {
        method: rquest::Method::POST,
        url: format!("{}/chat/completions", prod.base_url()),
        query: vec![],
        body: Some(body),
        response_kind: EndpointKind::ChatCompletions,
    };
    validate_plan(payload, &plan)?;
    Ok(plan)
}

pub(super) async fn read_native(response: rquest::Response) -> Result<Value, GatewayError> {
    let bytes =
        crate::protocol::upstream_body::collect_bounded_upstream_body(response, "OpenCode Chat")
            .await
            .map_err(|_| response_error())?;
    let value = crate::protocol::unique_json::parse(&bytes).map_err(|_| response_error())?;
    openai::chat_admission::validate(&value).map_err(|_| response_error())?;
    if value["choices"].as_array().unwrap().iter().any(|choice| {
        let reasoning = &choice["message"]["reasoning"];
        let reasoning_content = &choice["message"]["reasoning_content"];
        (!reasoning.is_null() && !reasoning.is_string())
            || (!reasoning_content.is_null() && !reasoning_content.is_string())
    }) {
        return Err(response_error());
    }
    Ok(value)
}

pub(super) async fn read_canonical(
    response: rquest::Response,
) -> Result<CanonicalRelayResponse, GatewayError> {
    let value = read_native(response).await?;
    let mut unpacked = openai::chat_admission::unpack(&value).map_err(|_| response_error())?;
    if let (Some(tokens), _) = observe(&value) {
        unpacked.usage = Some(tokens);
    }
    Ok(unpacked)
}

pub(crate) fn observe(body: &Value) -> (Option<TokenUsage>, &'static str) {
    let usage = &body["usage"];
    let oc_tokens = &usage["opencode"]["tokens"];
    let cache_read = usage["prompt_tokens_details"]["cached_tokens"]
        .as_u64()
        .or_else(|| usage["input_tokens_details"]["cached_tokens"].as_u64())
        .or_else(|| oc_tokens["cache_read"].as_u64());
    let cache_write = oc_tokens["cache_write_5m"]
        .as_u64()
        .zip(oc_tokens["cache_write_1h"].as_u64())
        .and_then(|(a, b)| a.checked_add(b))
        .or_else(|| oc_tokens["cache_write_5m"].as_u64())
        .or_else(|| oc_tokens["cache_write_1h"].as_u64())
        .filter(|n| *n > 0);
    let tokens = usage["prompt_tokens"]
        .as_u64()
        .zip(usage["completion_tokens"].as_u64())
        .and_then(|(prompt_tokens, completion_tokens)| {
            Some(TokenUsage {
                prompt_tokens,
                completion_tokens,
                total_tokens: usage["total_tokens"]
                    .as_u64()
                    .or_else(|| prompt_tokens.checked_add(completion_tokens))?,
                cache_read_input_tokens: cache_read,
                cache_creation_input_tokens: cache_write,
            })
        });
    let finish = match body["choices"][0]["finish_reason"].as_str() {
        Some("stop") => "stop",
        Some("tool_calls" | "function_call") => "tool_calls",
        Some("content_filter") => "content_filter",
        Some("length") => "length",
        _ => "other_provider_reason",
    };
    (tokens, finish)
}

#[cfg(all(test, feature = "line-opencode-official-api"))]
#[path = "chat_tests.rs"]
mod tests;
