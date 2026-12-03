//! Implicit conversation-prefix session token for multi-turn KV cache stickiness.
//!
//! Many OpenAI-compatible clients (`/v1/chat/completions`, third-party IDE plugins)
//! send multi-turn transcripts without a `session-id` header or `prompt_cache_key`.
//! Hashing the invariant conversation anchor (endpoint, leading system prompt prefix,
//! tool declarations, and first non-system turn) keeps multi-turn requests pinned to
//! the same `(provider, credential)` inside `SmartRouting` without mutating outbound
//! upstream JSON bodies. Single-turn stateless prompts (`messages.len() < 2`) return
//! `None` so independent one-off requests continue round-robin load distribution.

use crate::protocol::canonical::{CanonicalRelayRequest, ContentPart, EndpointKind, MessageRole};
use sha2::{Digest, Sha256};

const MAX_SYSTEM_PREFIX_BYTES: usize = 2048;
const MAX_FIRST_TURN_BYTES: usize = 512;
const MAX_TOOL_FINGERPRINTS: usize = 32;

fn truncate_utf8(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn feed_len_prefixed(hasher: &mut Sha256, tag: u8, bytes: &[u8]) {
    hasher.update([tag]);
    hasher.update((bytes.len() as u32).to_le_bytes());
    hasher.update(bytes);
}

pub(super) fn implicit_session_token(req: &CanonicalRelayRequest) -> Option<String> {
    if !matches!(
        req.endpoint_kind,
        EndpointKind::ChatCompletions
            | EndpointKind::Messages
            | EndpointKind::Responses
            | EndpointKind::Completions
    ) {
        return None;
    }
    // Single-message prompts are stateless one-shots; only multi-turn / system+user
    // transcripts carry reusable KV prefix state across turns.
    if req.messages.len() < 2 {
        return None;
    }

    let mut hasher = Sha256::new();
    let endpoint_tag: u8 = match req.endpoint_kind {
        EndpointKind::ChatCompletions => 1,
        EndpointKind::Messages => 2,
        EndpointKind::Responses => 3,
        EndpointKind::Completions => 4,
        _ => return None,
    };
    hasher.update([endpoint_tag]);

    let mut contributed = false;
    let mut system_budget = MAX_SYSTEM_PREFIX_BYTES;
    for msg in &req.messages {
        if msg.role != MessageRole::System {
            break;
        }
        for part in &msg.content {
            if system_budget == 0 {
                break;
            }
            if let Some(text) = part.as_text() {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let slice = truncate_utf8(trimmed, system_budget);
                    feed_len_prefixed(&mut hasher, b'S', slice.as_bytes());
                    system_budget = system_budget.saturating_sub(slice.len());
                    contributed = true;
                }
            }
        }
    }

    for tool in req.tools.iter().take(MAX_TOOL_FINGERPRINTS) {
        feed_len_prefixed(&mut hasher, b'T', tool.tool_type.as_bytes());
        if let Some(name) = tool.name.as_deref() {
            feed_len_prefixed(&mut hasher, b'N', name.as_bytes());
        }
        contributed = true;
    }

    if let Some(first_turn) = req.messages.iter().find(|m| m.role != MessageRole::System) {
        let role_byte = match first_turn.role {
            MessageRole::User => b'U',
            MessageRole::Assistant => b'A',
            MessageRole::Tool => b'R',
            MessageRole::System => b'S',
        };
        hasher.update([role_byte]);
        let mut turn_budget = MAX_FIRST_TURN_BYTES;
        for part in &first_turn.content {
            if turn_budget == 0 {
                break;
            }
            match part {
                ContentPart::ImageUrl { image_url, .. } if !image_url.is_empty() => {
                    let slice = truncate_utf8(image_url, turn_budget);
                    feed_len_prefixed(&mut hasher, b'I', slice.as_bytes());
                    turn_budget = turn_budget.saturating_sub(slice.len());
                    contributed = true;
                }
                _ => {
                    if let Some(text) = part.as_text() {
                        let trimmed = text.trim();
                        if !trimmed.is_empty() {
                            let slice = truncate_utf8(trimmed, turn_budget);
                            feed_len_prefixed(&mut hasher, b'M', slice.as_bytes());
                            turn_budget = turn_budget.saturating_sub(slice.len());
                            contributed = true;
                        }
                    }
                }
            }
        }
    }

    if !contributed {
        return None;
    }
    let digest = hasher.finalize();
    Some(format!("implicit-prefix:{}", hex::encode(&digest[..16])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::canonical::{CanonicalMessage, ProtocolFamily};
    use std::collections::HashMap;

    fn msg(role: MessageRole, text: &str) -> CanonicalMessage {
        CanonicalMessage {
            role,
            content: vec![ContentPart::Text {
                text: text.to_owned(),
            }],
            name: None,
            tool_call_id: None,
            tool_calls: Vec::new(),
        }
    }

    fn base_req(messages: Vec<CanonicalMessage>) -> CanonicalRelayRequest {
        CanonicalRelayRequest {
            protocol_family: ProtocolFamily::OpenAi,
            endpoint_kind: EndpointKind::ChatCompletions,
            requested_model: Some("gpt-5.4".to_owned()),
            stream: true,
            messages,
            tools: Vec::new(),
            tool_choice: None,
            reasoning: None,
            metadata: None,
            raw_body: serde_json::json!({}),
            previous_response_id: None,
            explicit_session_key: None,
            extra: HashMap::new(),
        }
    }

    #[test]
    fn single_message_remains_stateless_while_multi_turn_preserves_prefix_token() {
        let single = base_req(vec![msg(MessageRole::User, "hello")]);
        assert!(implicit_session_token(&single).is_none());

        let turn1 = base_req(vec![
            msg(MessageRole::System, "You are a Rust systems architect."),
            msg(MessageRole::User, "Design a bounded SSE parser."),
        ]);
        let turn2 = base_req(vec![
            msg(MessageRole::System, "You are a Rust systems architect."),
            msg(MessageRole::User, "Design a bounded SSE parser."),
            msg(MessageRole::Assistant, "Here is the state machine..."),
            msg(MessageRole::User, "Now add zero-allocation frame probing."),
        ]);
        let other = base_req(vec![
            msg(MessageRole::System, "You are a Rust systems architect."),
            msg(MessageRole::User, "Write a SQLite migration instead."),
        ]);

        let tok1 = implicit_session_token(&turn1).expect("turn1 token");
        let tok2 = implicit_session_token(&turn2).expect("turn2 token");
        let tok_other = implicit_session_token(&other).expect("other token");
        assert_eq!(tok1, tok2, "appended turns must keep identical prefix key");
        assert_ne!(tok1, tok_other, "distinct first user turn must not collide");
    }
}
