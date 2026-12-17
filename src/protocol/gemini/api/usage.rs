use crate::protocol::canonical::TokenUsage;
use serde_json::{json, Value};

/// Usage metadata is cumulative. Missing or invalid fields must not erase a
/// preceding frame, and a cache counter absent upstream is not a measured zero.
pub(super) fn observe(latest: &mut Option<TokenUsage>, metadata: &Value) {
    let count = |key: &str| metadata.get(key).and_then(Value::as_u64);
    let prompt = count("promptTokenCount");
    let completion = count("candidatesTokenCount");
    let total = count("totalTokenCount");
    let cached = count("cachedContentTokenCount");
    if [prompt, completion, total, cached]
        .iter()
        .all(Option::is_none)
    {
        return;
    }
    let u = latest.get_or_insert_with(TokenUsage::default);
    u.prompt_tokens = prompt.unwrap_or(u.prompt_tokens);
    u.completion_tokens = completion.unwrap_or(u.completion_tokens);
    u.total_tokens = total.unwrap_or(u.total_tokens);
    u.cache_read_input_tokens = cached.or(u.cache_read_input_tokens);
}

pub(super) fn to_metadata(usage: &TokenUsage) -> Value {
    let mut metadata = json!({
        "promptTokenCount": usage.prompt_tokens,
        "candidatesTokenCount": usage.completion_tokens,
        "totalTokenCount": usage.total_tokens,
    });
    if let Some(cached) = usage.cache_read_input_tokens {
        metadata["cachedContentTokenCount"] = json!(cached);
    }
    metadata
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_wire_cache_survives_chat_translation_and_audit_extraction() {
        for cached in [None, Some(0), Some(1024)] {
            let mut metadata =
                json!({"promptTokenCount":1800,"candidatesTokenCount":8,"totalTokenCount":1808});
            if let Some(n) = cached {
                metadata["cachedContentTokenCount"] = json!(n);
            }
            let raw = json!({"candidates":[{"content":{"parts":[{"text":"ok"}]}}],"usageMetadata":metadata});
            let sse = format!("data: {raw}\n\n");
            let parsed = super::super::parse_response(&raw, "gemini-flash-latest").unwrap();
            let streamed = super::super::stream::accumulate_gemini_stream_bytes(
                sse.as_bytes(),
                "gemini-flash-latest",
            )
            .unwrap();
            for resp in [parsed, streamed] {
                let body = crate::protocol::openai::build_chat_completions_success(
                    "id",
                    1,
                    &resp.model,
                    &resp.text,
                    resp.usage.as_ref(),
                    &resp.tool_calls,
                    None,
                );
                let usage =
                    crate::redis::usage_tracking::parse_upstream_usage(&body, "openai").unwrap();
                assert_eq!(usage.cache_read_input_tokens, cached);
                assert_eq!((usage.prompt_tokens, usage.total_tokens), (1800, 1808));
            }
        }
    }

    #[test]
    fn cumulative_cached_count_is_optional_not_additive() {
        let mut u = None;
        observe(&mut u, &json!({"cachedContentTokenCount":null}));
        assert!(u.is_none());
        observe(&mut u, &json!({"promptTokenCount":50}));
        assert!(to_metadata(u.as_ref().unwrap())
            .get("cachedContentTokenCount")
            .is_none());
        for value in [json!(17), json!(17), json!(-1), Value::Null] {
            observe(&mut u, &json!({"cachedContentTokenCount":value}));
        }
        observe(&mut u, &json!({"totalTokenCount":53}));
        assert_eq!(
            to_metadata(u.as_ref().unwrap())["cachedContentTokenCount"],
            17
        );
        observe(&mut u, &json!({"cachedContentTokenCount":0}));
        assert_eq!(
            to_metadata(u.as_ref().unwrap())["cachedContentTokenCount"],
            0
        );
    }
}
