//! Replay only confirmed bridge observations from an exact, caller-supplied history.
//! The parked session stores positions/identities, never image bytes, URLs or tool text.
use super::{events::Events, tool_image_bridge::Source};
use crate::protocol::dots::request::{Prepared, ToolResult};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn reject_unbound_images(prepared: &Prepared) -> Result<(), crate::error::GatewayError> {
    if prepared.history.iter().any(|message| {
        message["role"] == "tool"
            && message["content"]
                .as_array()
                .is_some_and(|parts| parts.iter().any(|part| part["type"] == "image_url"))
    }) {
        // A cold text projection cannot preserve tool-result image roles or verify their source.
        // Reject rather than promote even a client-claimed successful result to user input.
        return Err(super::invalid(
            "dots_tool_image_history_unbound",
            "Dots 历史工具图片要求匹配的活动会话；不能在冷启动时作为普通输入重放。",
        ));
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct ImageReplay {
    // Positions refer to the bounded append-only fingerprint history (at most 512).
    sources: BTreeMap<usize, Source>,
}

impl ImageReplay {
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.sources.clear();
    }

    // Called only after both SteerTurn and the complete native result batch succeeded.
    pub(super) fn record(&mut self, events: &Events, results: &[ToolResult], history_len: usize) {
        let start = history_len
            .checked_sub(results.len())
            .expect("claimed result history");
        for (index, result) in results.iter().enumerate() {
            if result.success
                && result
                    .content_items
                    .iter()
                    .any(|item| item.get("inputImage").is_some())
            {
                let call = events
                    .calls
                    .iter()
                    .find(|call| call.call_id == result.call_id)
                    .expect("validated whole tool result set");
                self.sources
                    .insert(start + index, Source::new(events, call));
            }
        }
        assert!(self.sources.len() <= super::history::MAX_MESSAGES);
    }

    // Runtime has already verified the full history and atomically claimed its head.
    // A delta has no old bytes to replay; do not infer them from fingerprints.
    pub(super) fn augment(&self, prepared: &mut Prepared, verified_history_len: usize) {
        if prepared.history.len() != verified_history_len {
            return;
        }
        let mut input = Vec::new();
        for (&position, source) in &self.sources {
            assert!(
                position + 1 < verified_history_len,
                "image source must precede new user input"
            );
            let message = &prepared.history[position];
            assert!(message["role"] == "tool" && message["dots_tool_failed"] != true);
            let images: Vec<&Value> = message["content"]
                .as_array()
                .expect("canonical content")
                .iter()
                .filter(|part| part["type"] == "image_url")
                .map(|part| &part["image_url"])
                .collect();
            source.append(&mut input, &images, true);
        }
        if !input.is_empty() {
            // The new user input stays last and unchanged. No historical text or answer is copied.
            input.extend(
                prepared.tail_input["values"]
                    .as_array()
                    .expect("native tail input")
                    .iter()
                    .cloned(),
            );
            prepared.tail_input = json!({"values":input});
        }
    }
}
