//! Preserve bounded, sanitized stream failure evidence without changing replay behavior.
use futures::StreamExt;
use std::{error::Error, sync::Arc};

#[derive(Clone)]
pub(super) struct Failure {
    pub message: String,
    pub classified: Option<crate::error::GatewayError>,
}
pub(super) type FailureEvidence = Arc<parking_lot::Mutex<Option<Failure>>>;

pub(super) fn observe(stream: super::ByteStream) -> (super::ByteStream, FailureEvidence) {
    let evidence = Arc::new(parking_lot::Mutex::new(None));
    let captured = Arc::clone(&evidence);
    let mut decoder = crate::protocol::stream_decode::BoundedSseDecoder::new(64 * 1024);
    let stream = stream.map(move |result| {
        if let Err(error) = &result {
            *captured.lock() = Some(capture(error));
        } else if let Ok(bytes) = &result {
            decoder.push_chunk(bytes.clone());
            while let crate::protocol::stream_decode::DecodeStep::Frame(frame) =
                decoder.decode_next()
            {
                if !frame_may_carry_failure(&frame) {
                    continue;
                }
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&frame.data) else {
                    continue;
                };
                let error = value
                    .get("error")
                    .filter(|v| !v.is_null())
                    .or_else(|| value.pointer("/response/error").filter(|v| !v.is_null()));
                let kind = value
                    .get("type")
                    .and_then(|v| v.as_str())
                    .or(frame.event_name.as_deref())
                    .unwrap_or("");
                if error.is_some()
                    || matches!(kind, "error" | "response.failed" | "response.cancelled")
                {
                    let message = error
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| kind.to_owned());
                    *captured.lock() = Some(Failure {
                        message: crate::error::sanitize_provider_error_message(&message),
                        classified: None,
                    });
                }
            }
        }
        result
    });
    (Box::pin(stream), evidence)
}

/// Capture endpoint encoder/budget errors without parsing native binary bytes as SSE.
pub(super) fn observe_errors(
    stream: super::ByteStream,
    evidence: FailureEvidence,
) -> super::ByteStream {
    Box::pin(stream.map(move |result| {
        if let Err(error) = &result {
            *evidence.lock() = Some(capture(error));
        }
        result
    }))
}

fn capture(error: &super::StreamError<rquest::Error>) -> Failure {
    let classified = match error {
        super::StreamError::Protocol(error) => error.gateway_error().cloned(),
        _ => None,
    };
    Failure {
        message: describe(error),
        classified,
    }
}

fn describe(error: &(dyn Error + 'static)) -> String {
    // Bound both chain traversal and retained text; never persist unsanitized URLs/secrets.
    let mut parts = Vec::new();
    let mut current = Some(error);
    for _ in 0..8 {
        let Some(cause) = current else { break };
        let message = crate::error::sanitize_provider_error_message(&cause.to_string());
        if parts.last() != Some(&message) {
            parts.push(message);
        }
        current = cause.source();
    }
    crate::error::sanitize_provider_error_message(&parts.join(": "))
}

fn frame_may_carry_failure(frame: &crate::protocol::sse_parse::SseFrame) -> bool {
    if frame.data.is_empty() || frame.data == "[DONE]" {
        return false;
    }
    if frame.event_name.as_deref().is_some_and(|event| {
        matches!(event, "error" | "response.failed" | "response.cancelled")
            || event.contains("error")
            || event.contains("failed")
            || event.contains("cancelled")
    }) {
        return true;
    }
    frame.data.contains("error")
        || frame.data.contains("failed")
        || frame.data.contains("cancelled")
        || frame.data.contains("\\u")
        || frame.data.contains("\\U")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::sse_parse::SseFrame;

    #[test]
    fn preserves_nested_failure_without_duplicate_wrappers() {
        let error = std::io::Error::other("connection reset by peer");
        assert_eq!(describe(&error), "connection reset by peer");
    }

    #[test]
    fn skips_ordinary_deltas_while_retaining_failure_candidates() {
        assert!(!frame_may_carry_failure(&SseFrame {
            event_name: None,
            data: r#"{"choices":[{"delta":{"content":"hello"},"finish_reason":null}]}"#.into(),
        }));
        assert!(!frame_may_carry_failure(&SseFrame {
            event_name: Some("response.output_text.delta".into()),
            data: r#"{"type":"response.output_text.delta","delta":"hello"}"#.into(),
        }));
        assert!(frame_may_carry_failure(&SseFrame {
            event_name: Some("error".into()),
            data: "{}".into(),
        }));
        assert!(frame_may_carry_failure(&SseFrame {
            event_name: None,
            data: r#"{"type":"response.failed","response":{"status":"failed"}}"#.into(),
        }));
        assert!(frame_may_carry_failure(&SseFrame {
            event_name: None,
            data: r#"{"error":{"message":"rate limit"}}"#.into(),
        }));
    }
}
