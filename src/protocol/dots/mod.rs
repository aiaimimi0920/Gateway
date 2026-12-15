//! Dots / Codex Cloud ASB: explicit private channel, not the Codex Responses API.
#[cfg(test)]
mod capabilities_tests;
mod compatibility;
#[cfg(test)]
mod compatibility_tests;
pub(crate) mod images;
mod input;
#[cfg(test)]
mod input_tests;
mod material;
pub(crate) mod media;
mod namespace;
mod parameters;
pub(crate) mod reasoning;
pub(crate) mod request;
mod structured;
#[cfg(test)]
mod tests;
mod tools;
pub(crate) mod web_search;
pub(crate) use compatibility::CustomInput;
pub(crate) use namespace::ToolIdentity;
#[cfg(test)]
pub(crate) use namespace::TEST_DESKTOP_TOOLS;

use crate::error::{FallbackHint, GatewayError};
pub use material::{owns_payload, validate};

pub const ADAPTER: &str = "dots_compatible";
pub const BASE_URL: &str = "https://codex-cloud-backend.chatgpt.com";
pub const AUTH_MODE: &str = "dots_access_token";

pub(crate) fn stop(mut error: GatewayError) -> GatewayError {
    // A turn or tool response may already have reached the cloud. Never replay it.
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: "Dots requests are not resubmitted or moved to another account.".into(),
    };
    error
}

pub fn invalid() -> GatewayError {
    stop(
        GatewayError::bad_request(
            "Dots requires its fixed ASB endpoint and an explicitly imported access token.",
        )
        .with_code("dots_material_invalid"),
    )
}

pub(crate) fn unsupported() -> GatewayError {
    stop(GatewayError::bad_request(
        "Dots request contains unsupported or invalid fields; controls and media are never silently discarded.",
    )
    .with_code("dots_unsupported_request"))
}

// The message is returned to the caller and persisted in audit. Pass only
// fixed protocol field names or categories, never data from the request.
fn unsupported_detail(detail: &'static str) -> GatewayError {
    let mut error = unsupported();
    error.message.push(' ');
    error.message.push_str(detail);
    error
}

pub(crate) fn native_tools_unsupported() -> GatewayError {
    unsupported_detail(
        "Dots compatibility is disabled. `additional_tools`, namespace and custom tools require native Codex Responses or the Dots compatibility mode.",
    )
}

/// Client request mistakes and local Gateway concurrency/continuation guards
/// must not penalize upstream credential health, circuit breakers or rate-limit cooldowns.
pub(crate) fn local_neutral(error: &GatewayError) -> bool {
    error.code.as_deref().is_some_and(|code| {
        matches!(
            code,
            "dots_unsupported_request"
                | "dots_capacity"
                | "dots_caller_scope_required"
                | "dots_turn_limit"
                | "dots_tool_image_history_unbound"
                | "dots_required_search_unavailable"
                | "dots_image_workers_busy"
                | "dots_image_decode_busy"
                | "invalid_gemini_image_edit"
                | "gemini_image_workers_busy"
        ) || code.starts_with("dots_continuation_")
            || code.starts_with("dots_history_")
            || code.starts_with("dots_tool_results_")
    })
}
