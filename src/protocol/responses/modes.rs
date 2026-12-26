//! Recognize request semantics, never search arbitrary user text or rewrite effort.
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind};
use serde_json::Value;

#[derive(Clone, Copy, Default)]
pub(crate) struct NativeModes {
    pub persistent: bool,
    pub desktop_only: bool,
    pub priority: bool,
    pub unsupported_tier: bool,
}

impl NativeModes {
    pub fn requested(req: &CanonicalRelayRequest) -> Option<Self> {
        (req.endpoint_kind == EndpointKind::Responses)
            .then(|| Self::from_body(&req.raw_body))
            .flatten()
    }

    pub(super) fn from_body(body: &Value) -> Option<Self> {
        let tier = body["service_tier"].as_str();
        let priority = tier == Some("priority");
        let unsupported_tier =
            matches!(tier, Some("fast" | "ultrafast")) && body["model"] == "gpt-6.3-astra";
        let reasoning = &body["reasoning"];
        let mut upstream = reasoning["effort"] == "persistent"
            || body["reasoning_effort"] == "persistent"
            || experimental(reasoning);
        let mut desktop = turn_is_persistent(&body["client_metadata"]["x-codex-turn-metadata"]);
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
            if !desktop && reasoning["effort"] == "disabled" && item["role"] == "developer" {
                desktop = item["internal_chat_message_metadata_passthrough"]["content_item_kinds"]
                    .as_array()
                    .is_some_and(|kinds| {
                        kinds.iter().any(|k| {
                            k == "persistent_mode.instructions"
                                || k == "persistent_mode.turn_budget"
                        })
                    });
            }
        }
        let persistent = upstream || desktop;
        (persistent || priority || unsupported_tier).then_some(Self {
            persistent,
            desktop_only: desktop
                && !upstream
                && reasoning["effort"] == "disabled"
                && body.get("reasoning_effort").is_none()
                && !priority
                && !unsupported_tier,
            priority,
            unsupported_tier,
        })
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
