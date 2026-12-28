//! Recognize request semantics, never search arbitrary user text or rewrite effort.
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind};
use serde_json::Value;

#[derive(Clone, Copy, Default)]
pub(crate) struct NativeModes {
    // Closed audit labels only. Presence, never the label, gates native routing.
    pub persistent: Option<&'static str>,
    pub desktop_only: bool,
    pub priority: bool,
    pub ultrafast: bool,
}

impl NativeModes {
    pub fn requested(req: &CanonicalRelayRequest) -> Option<Self> {
        (req.endpoint_kind == EndpointKind::Responses)
            .then(|| Self::from_body(&req.raw_body))
            .flatten()
    }

    pub(super) fn from_body(body: &Value) -> Option<Self> {
        let tier = body["service_tier"].as_str();
        let priority = matches!(tier, Some("priority" | "fast"));
        let ultrafast = tier == Some("ultrafast");
        let reasoning = &body["reasoning"];
        let mut upstream = reasoning["effort"] == "persistent"
            || body["reasoning_effort"] == "persistent"
            || experimental(reasoning);
        let mut desktop = turn_is_persistent(&body["client_metadata"]["x-codex-turn-metadata"]);
        let disabled = reasoning["effort"] == "disabled";
        let mut budget_marker = false;
        // A desktop hint must never mask a server-side deadline or continuation.
        for item in body["input"].as_array().into_iter().flatten().rev() {
            if upstream {
                break;
            }
            upstream = match item["type"].as_str() {
                Some("configuration_update") => {
                    experimental(&item["reasoning"]) || item["reasoning"]["effort"] == "persistent"
                }
                Some(
                    "reasoning_deadline"
                    | "current_time_reminder"
                    | "clock_call"
                    | "clock_call_output",
                ) => true,
                _ => false,
            };
            if disabled && !budget_marker && item["role"] == "developer" {
                let kinds =
                    &item["internal_chat_message_metadata_passthrough"]["content_item_kinds"];
                for kind in kinds.as_array().into_iter().flatten() {
                    if kind == "persistent_mode.turn_budget" {
                        budget_marker = true;
                        desktop = true;
                        break;
                    }
                    desktop |= kind == "persistent_mode.instructions";
                }
            }
        }
        let persistent = if upstream {
            Some("upstream")
        } else if budget_marker {
            Some("desktop_with_budget_marker")
        } else {
            desktop.then_some("desktop")
        };
        (persistent.is_some() || priority || ultrafast).then_some(Self {
            persistent,
            desktop_only: desktop
                && !upstream
                && disabled
                && body.get("reasoning_effort").is_none()
                && !priority
                && !ultrafast,
            priority,
            ultrafast,
        })
    }

    // Only the Codex backend needs the legacy spelling. Check the actual plan
    // destination, not a caller-provided model, profile or substring of a URL.
    pub(crate) fn codex_fast_alias(req: &CanonicalRelayRequest, url: &str) -> bool {
        req.endpoint_kind == EndpointKind::Responses
            && req.raw_body["service_tier"] == "fast"
            && matches!(
                url.strip_prefix(crate::protocol::chatgpt::codex_client::BASE_URL),
                Some("/responses" | "/responses/compact")
            )
    }

    pub(crate) fn adapt_fast(req: &CanonicalRelayRequest, url: &str, body: &mut Value) {
        if Self::codex_fast_alias(req, url) && body["service_tier"] == "fast" {
            body["service_tier"] = Value::String("priority".into());
        }
    }
}

fn experimental(reasoning: &Value) -> bool {
    reasoning["experimental"]
        .get("persistent")
        .is_some_and(|p| !p.is_null() && p != false)
}

pub(super) fn validate(reasoning: &Value) -> Result<(), crate::error::GatewayError> {
    if experimental(reasoning) && !reasoning["effort"].is_null() {
        return Err(crate::error::GatewayError::bad_request(
            "Omit reasoning.effort when using reasoning.experimental.persistent.",
        )
        .with_code("conflicting_reasoning_modes"));
    }
    Ok(())
}

fn turn_is_persistent(metadata: &Value) -> bool {
    // Desktop also sends effort=disabled with a JSON-encoded turn metadata field.
    // Decode only that small field, not the whole request, and only on a possible hit.
    #[derive(serde::Deserialize)]
    struct Turn<'a> {
        reasoning_effort: &'a str,
    }
    match metadata {
        Value::String(s) if s.len() <= 65536 && s.contains("persistent") => {
            serde_json::from_str::<Turn<'_>>(s).is_ok_and(|v| v.reasoning_effort == "persistent")
        }
        Value::Object(_) => metadata["reasoning_effort"] == "persistent",
        _ => false,
    }
}
