//! Bounded negative memoization for upstream built-in tool capability refusals.
//!
//! When a provider explicitly rejects a non-function built-in tool (for example
//! `Tool 'image_generation' is not supported with gpt-5.4` on a Chat-bridged relay),
//! ordinary text and function-calling requests for that provider remain healthy, so
//! opening a model-wide circuit would unnecessarily shed valid traffic. Recording
//! `(provider_account_id, model, builtin_tool_signature)` for 30 minutes lets later
//! tool-bearing requests skip that incompatible provider in 0 ms whenever another
//! eligible candidate is available.

use crate::protocol::canonical::CanonicalRelayRequest;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const CAPACITY: usize = 1024;
const NEGATIVE_TTL: Duration = Duration::from_secs(30 * 60);

type MemoKey = (String, String, String);

static REJECTED_CAPABILITIES: LazyLock<Mutex<HashMap<MemoKey, Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn builtin_tool_signature(req: &CanonicalRelayRequest) -> Option<String> {
    if req.tools.is_empty() {
        return None;
    }
    let mut kinds: Vec<String> = req
        .tools
        .iter()
        .map(|tool| tool.tool_type.trim())
        .filter(|kind| {
            !kind.is_empty()
                && !kind.eq_ignore_ascii_case("function")
                && !kind.eq_ignore_ascii_case("custom")
        })
        .map(|kind| kind.to_ascii_lowercase())
        .collect();
    if kinds.is_empty() {
        return None;
    }
    kinds.sort();
    kinds.dedup();
    Some(kinds.join(","))
}

pub(crate) fn remember(provider_account_id: &str, model: &str, req: &CanonicalRelayRequest) {
    let provider = provider_account_id.trim();
    let model = model.trim();
    if provider.is_empty() || model.is_empty() {
        return;
    }
    let Some(signature) = builtin_tool_signature(req) else {
        return;
    };
    let now = Instant::now();
    let key = (provider.to_owned(), model.to_ascii_lowercase(), signature);
    let mut map = REJECTED_CAPABILITIES.lock();
    if map.len() >= CAPACITY && !map.contains_key(&key) {
        map.retain(|_, recorded_at| now.saturating_duration_since(*recorded_at) < NEGATIVE_TTL);
        if map.len() >= CAPACITY {
            if let Some(oldest_key) = map
                .iter()
                .min_by_key(|(_, recorded_at)| **recorded_at)
                .map(|(k, _)| k.clone())
            {
                map.remove(&oldest_key);
            }
        }
    }
    map.insert(key, now);
}

pub(crate) fn is_rejected(
    provider_account_id: &str,
    model: &str,
    req: &CanonicalRelayRequest,
) -> bool {
    let provider = provider_account_id.trim();
    let model = model.trim();
    if provider.is_empty() || model.is_empty() {
        return false;
    }
    let Some(signature) = builtin_tool_signature(req) else {
        return false;
    };
    let key = (provider.to_owned(), model.to_ascii_lowercase(), signature);
    let mut map = REJECTED_CAPABILITIES.lock();
    let Some(&recorded_at) = map.get(&key) else {
        return false;
    };
    if recorded_at.elapsed() < NEGATIVE_TTL {
        true
    } else {
        map.remove(&key);
        false
    }
}

#[cfg(test)]
pub(crate) fn clear_for_tests() {
    REJECTED_CAPABILITIES.lock().clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::canonical::{CanonicalTool, EndpointKind, ProtocolFamily};

    fn sample_req(tool_types: &[&str]) -> CanonicalRelayRequest {
        CanonicalRelayRequest {
            protocol_family: ProtocolFamily::OpenAi,
            endpoint_kind: EndpointKind::Responses,
            requested_model: Some("gpt-5.4".to_owned()),
            stream: true,
            messages: Vec::new(),
            tools: tool_types
                .iter()
                .map(|kind| CanonicalTool {
                    tool_type: (*kind).to_owned(),
                    name: (*kind == "function").then(|| "read_file".to_owned()),
                    description: None,
                    input_schema: None,
                    raw: Default::default(),
                })
                .collect(),
            tool_choice: None,
            reasoning: None,
            metadata: None,
            raw_body: serde_json::json!({}),
            previous_response_id: None,
            explicit_session_key: None,
            extra: Default::default(),
        }
    }

    #[test]
    fn remembers_builtin_tool_refusal_without_blocking_plain_or_function_requests() {
        clear_for_tests();
        let img_req = sample_req(&["function", "image_generation"]);
        let fn_only_req = sample_req(&["function"]);
        let plain_req = sample_req(&[]);

        assert_eq!(
            builtin_tool_signature(&img_req).as_deref(),
            Some("image_generation")
        );
        assert!(builtin_tool_signature(&fn_only_req).is_none());

        remember("custom-api-2", "gpt-5.4", &img_req);
        assert!(is_rejected("custom-api-2", "gpt-5.4", &img_req));
        assert!(!is_rejected("custom-api-2", "gpt-5.4", &fn_only_req));
        assert!(!is_rejected("custom-api-2", "gpt-5.4", &plain_req));
        assert!(!is_rejected("managed-openai", "gpt-5.4", &img_req));
        clear_for_tests();
    }
}
