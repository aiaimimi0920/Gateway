//! Preserves AMD Token Factory `choices[*].message.reasoning` and validates Chat usage.
use super::*;
use crate::protocol::{canonical::TokenUsage, openai};
use serde_json::Value;

pub(super) async fn read_native(response: rquest::Response) -> Result<Value, GatewayError> {
    let bytes =
        crate::protocol::upstream_body::collect_bounded_upstream_body(response, "AMD Radeon Chat")
            .await
            .map_err(|_| response_error())?;
    let value = crate::protocol::unique_json::parse(&bytes).map_err(|_| response_error())?;
    openai::chat_admission::validate(&value).map_err(|_| response_error())?;
    if value["choices"].as_array().unwrap().iter().any(|choice| {
        let reasoning = &choice["message"]["reasoning"];
        !reasoning.is_null() && !reasoning.is_string()
    }) {
        return Err(response_error());
    }
    Ok(value)
}

pub(crate) fn observe(body: &Value) -> (Option<TokenUsage>, &'static str) {
    let usage = &body["usage"];
    let tokens = usage["prompt_tokens"]
        .as_u64()
        .zip(usage["completion_tokens"].as_u64())
        .and_then(|(prompt_tokens, completion_tokens)| {
            Some(TokenUsage {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens.checked_add(completion_tokens)?,
                cache_read_input_tokens: usage["prompt_tokens_details"]["cached_tokens"]
                    .as_u64()
                    .or_else(|| usage["input_tokens_details"]["cached_tokens"].as_u64()),
                cache_creation_input_tokens: None,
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
