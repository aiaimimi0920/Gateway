//! Preserve bounded, sanitized stream failure evidence without changing replay behavior.
use futures::StreamExt;
use std::{error::Error, sync::Arc};

#[derive(Clone)]
pub(super) struct Failure {
    pub message: String,
    pub classified: Option<crate::error::GatewayError>,
}
pub(super) type FailureEvidence = Arc<parking_lot::Mutex<Option<Failure>>>;

#[cfg(test)]
pub(super) fn observe(stream: super::ByteStream) -> (super::ByteStream, FailureEvidence) {
    observe_with_text(stream, None)
}

pub(super) fn observe_with_text(
    stream: super::ByteStream,
    text: Option<crate::model_availability::Evidence>,
) -> (super::ByteStream, FailureEvidence) {
    use crate::upstream::stream::observation::{
        BoundaryRule, ObservationLine, ObservationLines, SseFrameBuffer,
    };

    let evidence = Arc::new(parking_lot::Mutex::new(None));
    let captured = Arc::clone(&evidence);
    let mut lines = ObservationLines::new(64 * 1024, 65_536);
    let mut parser = SseFrameBuffer::default();
    let stream = stream.map(move |result| {
        if let Err(error) = &result {
            record_error(&captured, error);
        } else if let Ok(bytes) = &result {
            lines.feed(
                bytes,
                BoundaryRule::TrimCarriageReturns,
                |line| match line {
                    ObservationLine::Reset => parser.reset(),
                    ObservationLine::Text(line) => {
                        parser.feed_line(line, |event_name, data| {
                            if let Some(text) = &text {
                                text.frame(event_name, data);
                            }
                            if !frame_may_carry_failure(event_name, data) {
                                return;
                            }
                            let Ok(value) = serde_json::from_str::<serde_json::Value>(data) else {
                                return;
                            };
                            let error = value.get("error").filter(|v| !v.is_null()).or_else(|| {
                                value.pointer("/response/error").filter(|v| !v.is_null())
                            });
                            let kind = value
                                .get("type")
                                .and_then(|v| v.as_str())
                                .or(event_name)
                                .unwrap_or("");
                            if error.is_some()
                                || matches!(
                                    kind,
                                    "error" | "response.failed" | "response.cancelled"
                                )
                            {
                                let message = error
                                    .map(|v| v.to_string())
                                    .unwrap_or_else(|| kind.to_owned());
                                *captured.lock() = Some(Failure {
                                    message: crate::error::sanitize_provider_error_message(
                                        &message,
                                    ),
                                    classified: None,
                                });
                            }
                        });
                    }
                },
            );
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
            record_error(&evidence, error);
        }
        result
    }))
}

fn record_error(evidence: &FailureEvidence, error: &super::StreamError<rquest::Error>) {
    if let super::StreamError::NativeTransport(source) = error {
        // Both taps can see the same error. A late disconnect must not replace
        // an explicit provider rejection already observed on this stream.
        evidence.lock().get_or_insert_with(|| {
            let classified = crate::error::GatewayError::native_stream_interrupted(source);
            Failure {
                message: classified.message.clone(),
                classified: Some(classified),
            }
        });
        return;
    }
    let classified = match error {
        super::StreamError::Protocol(error) => error.gateway_error().cloned(),
        _ => None,
    };
    *evidence.lock() = Some(Failure {
        message: describe(error),
        classified,
    });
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

fn frame_may_carry_failure(event_name: Option<&str>, data: &str) -> bool {
    if data.is_empty() || data == "[DONE]" {
        return false;
    }
    if event_name.is_some_and(|event| {
        matches!(event, "error" | "response.failed" | "response.cancelled")
            || event.contains("error")
            || event.contains("failed")
            || event.contains("cancelled")
    }) {
        return true;
    }
    data.contains("error")
        || data.contains("failed")
        || data.contains("cancelled")
        || data.contains("\\u")
        || data.contains("\\U")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;

    #[test]
    fn preserves_nested_failure_without_duplicate_wrappers() {
        let error = std::io::Error::other("connection reset by peer");
        assert_eq!(describe(&error), "connection reset by peer");
    }

    #[test]
    fn skips_ordinary_deltas_while_retaining_failure_candidates() {
        assert!(!frame_may_carry_failure(
            None,
            r#"{"choices":[{"delta":{"content":"hello"},"finish_reason":null}]}"#,
        ));
        assert!(!frame_may_carry_failure(
            Some("response.output_text.delta"),
            r#"{"type":"response.output_text.delta","delta":"hello"}"#,
        ));
        assert!(frame_may_carry_failure(Some("error"), "{}"));
        assert!(frame_may_carry_failure(
            None,
            r#"{"type":"response.failed","response":{"status":"failed"}}"#,
        ));
        assert!(frame_may_carry_failure(
            None,
            r#"{"error":{"message":"rate limit"}}"#,
        ));
    }

    #[tokio::test]
    async fn captures_error_frame_after_oversized_frame_and_fragmented_bom() {
        let oversized = format!(
            "data: {{\"choices\":[{{\"delta\":{{\"content\":\"{}\"}}}}]}}\n\n",
            "x".repeat(70 * 1024)
        );
        let tail_err = "data: {\"error\":{\"message\":\"later_same_chunk_error\"}}\n\n";
        let same_chunk = Bytes::from(format!("{oversized}{tail_err}"));
        let (stream, evidence) = observe(Box::pin(futures::stream::iter([Ok(same_chunk)])));
        stream.collect::<Vec<_>>().await;
        assert!(evidence
            .lock()
            .as_ref()
            .is_some_and(|f| f.message.contains("later_same_chunk_error")));

        let split_at = oversized.len() / 2;
        let split_err = "data: {\"error\":{\"message\":\"later_next_chunk_error\"}}\n\n";
        let chunks = [
            Ok(Bytes::copy_from_slice(&oversized.as_bytes()[..split_at])),
            Ok(Bytes::copy_from_slice(&oversized.as_bytes()[split_at..])),
            Ok(Bytes::from(split_err)),
        ];
        let (stream, evidence) = observe(Box::pin(futures::stream::iter(chunks)));
        stream.collect::<Vec<_>>().await;
        assert!(evidence
            .lock()
            .as_ref()
            .is_some_and(|f| f.message.contains("later_next_chunk_error")));

        let bom_err = b"\xef\xbb\xbfdata: {\"error\":{\"message\":\"bom_error\"}}\n\n";
        let bom_chunks = bom_err
            .iter()
            .map(|b| Ok(Bytes::copy_from_slice(&[*b])))
            .collect::<Vec<_>>();
        let (stream, evidence) = observe(Box::pin(futures::stream::iter(bom_chunks)));
        stream.collect::<Vec<_>>().await;
        assert!(evidence
            .lock()
            .as_ref()
            .is_some_and(|f| f.message.contains("bom_error")));
    }
}
