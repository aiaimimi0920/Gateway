//! Observe response-level completion without consuming ahead or changing forwarded bytes.
use std::pin::Pin;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use crate::protocol::responses::service_tier::{actual, Report};
use bytes::Bytes;
use futures::{Stream, StreamExt};
use serde_json::Value;

use super::observation::{BoundaryRule, ObservationLine, ObservationLines, SseFrameBuffer};

pub(crate) fn tap<E: Send + 'static>(
    inner: Pin<Box<dyn Stream<Item = Result<Bytes, E>> + Send>>,
) -> (impl Stream<Item = Result<Bytes, E>> + Send, Arc<AtomicBool>) {
    tap_with_tier(inner, None)
}

pub(super) fn tap_with_tier<E: Send + 'static>(
    inner: Pin<Box<dyn Stream<Item = Result<Bytes, E>> + Send>>,
    tier: Option<Report>,
) -> (impl Stream<Item = Result<Bytes, E>> + Send, Arc<AtomicBool>) {
    let completed = Arc::new(AtomicBool::new(false));
    let mut capture = Capture {
        tier,
        completed: Arc::clone(&completed),
        lines: ObservationLines::default(),
        parser: SseFrameBuffer::default(),
        untrusted: false,
    };
    let stream = inner.map(move |result| {
        match &result {
            Ok(bytes) => capture.feed(bytes),
            Err(_) => capture.reject(),
        }
        result
    });
    (stream, completed)
}

struct Capture {
    tier: Option<Report>,
    completed: Arc<AtomicBool>,
    lines: ObservationLines,
    parser: SseFrameBuffer,
    untrusted: bool,
}

impl Capture {
    fn reject(&mut self) {
        self.untrusted = true;
        if let Some(tier) = &self.tier {
            *tier.lock() = None;
        }
        self.completed.store(false, Ordering::Release);
    }

    fn feed(&mut self, bytes: &Bytes) {
        let mut lines = std::mem::take(&mut self.lines);
        let mut parser = std::mem::take(&mut self.parser);
        lines.feed(
            bytes,
            BoundaryRule::TrimCarriageReturns,
            |line| match line {
                ObservationLine::Reset => {
                    // Oversize/allocation failures cannot hide a conflicting terminal/error.
                    parser.reset();
                    self.reject();
                }
                ObservationLine::Text(line) => {
                    parser.feed_line(line, |event_name, data| {
                        self.observe(event_name, data);
                    });
                }
            },
        );
        self.parser = parser;
        self.lines = lines;
    }

    fn observe(&mut self, event: Option<&str>, data: &str) {
        if self.untrusted || data.is_empty() || data == "[DONE]" {
            return;
        }
        if is_non_terminal_candidate(event, data) {
            if let Ok(probe) = serde_json::from_str::<DeltaProbe<'_>>(data) {
                let kind = probe.kind.as_deref();
                if event.is_some() && kind.is_some() && event != kind {
                    self.reject();
                    return;
                }
                let kind = event.or(kind).unwrap_or_default();
                if !is_lifecycle_or_error_kind(kind) {
                    return;
                }
            }
        }
        let Ok(value) = serde_json::from_str::<Value>(data) else {
            self.reject();
            return;
        };
        let kind = value.get("type").and_then(Value::as_str);
        if event.is_some() && kind.is_some() && event != kind {
            self.reject();
            return;
        }
        let kind = event.or(kind).unwrap_or_default();
        if matches!(kind, "error" | "response.failed" | "response.cancelled")
            || value.get("error").is_some_and(|v| !v.is_null())
            || value
                .pointer("/response/error")
                .is_some_and(|v| !v.is_null())
        {
            self.reject();
        } else if matches!(kind, "response.completed" | "response.incomplete") {
            let expected = if kind == "response.completed" {
                "completed"
            } else {
                "incomplete"
            };
            if value.pointer("/response/status").and_then(Value::as_str) == Some(expected) {
                if let Some(tier) = &self.tier {
                    *tier.lock() = actual(&value["response"]);
                }
                self.completed.store(true, Ordering::Release);
            } else {
                self.reject();
            }
        } else if matches!(kind, "response.created" | "response.in_progress") {
            if let Some(tier) = &self.tier {
                *tier.lock() = None;
            }
            self.completed.store(false, Ordering::Release);
        }
    }
}

#[derive(serde::Deserialize)]
struct DeltaProbe<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<std::borrow::Cow<'a, str>>,
}

fn is_lifecycle_or_error_kind(kind: &str) -> bool {
    matches!(
        kind,
        "error"
            | "response.failed"
            | "response.cancelled"
            | "response.completed"
            | "response.incomplete"
            | "response.created"
            | "response.in_progress"
    )
}

fn is_non_terminal_candidate(event: Option<&str>, data: &str) -> bool {
    !event.is_some_and(is_lifecycle_or_error_kind)
        && data.trim_ascii_start().starts_with('{')
        && !data.contains("\"error\"")
        && !data.contains("\\u")
        && !data.contains("\\U")
}

#[cfg(test)]
#[path = "responses_terminal_capture_tests.rs"]
mod tests;
