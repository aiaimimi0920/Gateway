// ---------------------------------------------------------------------------
// OpenAI Responses API adapter — pack / unpack / builder helpers
//
// Handles the simpler `POST /v1/responses` format.
// ---------------------------------------------------------------------------

mod accumulate;
mod completeness;
mod desktop_tools;
mod modes;
pub(crate) mod service_tier;
pub(crate) use modes::NativeModes;
mod input_arguments;
mod input_call_ids;
mod input_ids;
pub(crate) mod native_admission;
pub(crate) mod native_stream;
mod normalize;
pub(crate) use input_arguments::normalize_input_arguments;
pub(crate) use input_call_ids::normalize_input_call_ids;
pub(crate) use input_ids::sanitize_replayed_message_ids;

pub(crate) fn has_compaction_input(
    req: &crate::protocol::canonical::CanonicalRelayRequest,
) -> bool {
    req.endpoint_kind == crate::protocol::canonical::EndpointKind::Responses
        && req.raw_body["input"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["type"] == "compaction"))
}

pub(crate) fn normalize_outbound_input(
    body: &mut serde_json::Value,
) -> Result<(), crate::error::GatewayError> {
    normalize_replayed_input_representation(body);
    normalize_input_call_ids(body)
}

pub(crate) fn normalize_compact_input(
    body: &mut serde_json::Value,
) -> Result<(), crate::error::GatewayError> {
    normalize_input_arguments(body);
    input_call_ids::normalize_wire_call_ids(body, true)
}

fn normalize_replayed_input_representation(body: &mut serde_json::Value) {
    normalize_input_arguments(body);
    sanitize_replayed_message_ids(body);
}

pub(crate) fn preserves_replayed_input(
    original: &serde_json::Value,
    planned: &serde_json::Value,
) -> bool {
    if original == planned {
        return true;
    }
    // Match only the wire representation changes, not call-ID repair, which
    // can re-link history or turn an unpaired tool output into a user message.
    let mut expected = serde_json::json!({"input": original});
    normalize_replayed_input_representation(&mut expected);
    &expected["input"] == planned
}
mod pack;
mod response;
mod stream_support;
mod terminal;
mod to_openai_chat;
mod to_openai_chat_tools;
mod to_responses;
mod to_responses_events;
use crate::protocol::stream_error::StreamError;
use crate::protocol::stream_error_legacy::with_transport_error;

pub use accumulate::{
    accumulate_responses_sse_stream, accumulate_responses_sse_stream_with_error,
    accumulate_responses_stream,
};
pub use completeness::require_responses_completion;
#[cfg(test)]
pub(crate) use desktop_tools::{delegation_fixture, desktop_tools_fixture};
pub(crate) use desktop_tools::{has_desktop_tool_envelope, is_codex_standalone_context};
pub use normalize::normalize_responses;
pub(crate) use normalize::reject_native_computer_repack;
pub use pack::{pack_responses, pack_responses_bridge, pack_responses_preserving_system};
use response::normalize_arguments_value;
pub use response::{build_responses_success, unpack_responses_response};
pub use to_openai_chat::translate_responses_sse_to_openai_chat_with_error;
pub(crate) use to_responses::translate_cursor_sse_to_responses;
pub use to_responses::{
    translate_openai_sse_to_responses, translate_openai_sse_to_responses_with_error,
};

#[cfg(test)]
use accumulate::{accumulate_responses_sse_bytes, accumulate_responses_sse_stream_with_limit};
/// 旧客户端入口留在 facade；协议实现只依赖调用者的错误类型。
pub fn translate_responses_sse_to_openai_chat(
    inner: impl futures::Stream<Item = Result<bytes::Bytes, rquest::Error>> + Send + 'static,
    model: String,
) -> impl futures::Stream<Item = Result<bytes::Bytes, StreamError<rquest::Error>>> + Send + 'static
{
    translate_responses_sse_to_openai_chat_with_error(with_transport_error(inner), model)
}

#[cfg(test)]
fn translate_responses_sse_to_openai_chat_with_limit(
    inner: impl futures::Stream<Item = Result<bytes::Bytes, rquest::Error>> + Send + 'static,
    model: String,
    max_frame_bytes: usize,
) -> impl futures::Stream<Item = Result<bytes::Bytes, StreamError<rquest::Error>>> + Send + 'static
{
    to_openai_chat::translate_responses_sse_to_openai_chat_with_limit_and_error(
        with_transport_error(inner),
        model,
        max_frame_bytes,
    )
}
#[cfg(test)]
use to_responses::translate_openai_sse_to_responses_with_limit;

// ---------------------------------------------------------------------------
// Streaming translators
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;
