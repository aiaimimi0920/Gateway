//! Streaming token-usage observation and provider usage normalization.
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use bytes::Bytes;
use futures::Stream;
use serde_json::Value;

use crate::protocol::canonical::TokenUsage;

use super::observation::{BoundaryRule, ObservationLine, ObservationLines};
use super::{NativeResponsesObserver, ObservationScope};

const MAX_RETAINED_BUFFER_BYTES: usize = 64 * 1024;

struct UsageTappedStream<E> {
    inner: Pin<Box<dyn Stream<Item = Result<Bytes, E>> + Send>>,
    capture: SseUsageCapture,
}

#[derive(Debug)]
struct SseUsageCapture {
    scope: ObservationScope,
    latest_usage: Arc<Mutex<Option<TokenUsage>>>,
    lines: ObservationLines,
    pending_event: String,
    has_event: bool,
    pending_data: String,
    has_data: bool,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
    reported_total_tokens: Option<u64>,
    prompt_reported: bool,
    completion_reported: bool,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
}

pub fn tap_sse_usage(
    inner: impl Stream<Item = Result<Bytes, rquest::Error>> + Send + 'static,
) -> (
    impl Stream<Item = Result<Bytes, rquest::Error>> + Send + 'static,
    Arc<Mutex<Option<TokenUsage>>>,
) {
    tap_sse_usage_with_error(inner)
}

/// usage 观察仅处理成功字节，保留传输或协议错误的原始类型和对象。
pub fn tap_sse_usage_with_error<E: Send + 'static>(
    inner: impl Stream<Item = Result<Bytes, E>> + Send + 'static,
) -> (
    impl Stream<Item = Result<Bytes, E>> + Send + 'static,
    Arc<Mutex<Option<TokenUsage>>>,
) {
    tap_usage_mode(inner, ObservationScope::Generic)
}

/// Native Messages extensions are opaque; only validated native counters can affect billing.
pub(crate) fn tap_messages_usage_with_error<E: Send + 'static>(
    inner: impl Stream<Item = Result<Bytes, E>> + Send + 'static,
) -> (
    impl Stream<Item = Result<Bytes, E>> + Send + 'static,
    Arc<Mutex<Option<TokenUsage>>>,
) {
    tap_usage_mode(inner, ObservationScope::Messages)
}

/// The product guard validates and releases exactly one authoritative terminal envelope.
pub(crate) fn tap_native_responses_usage_with_error<E: Send + 'static>(
    inner: impl Stream<Item = Result<Bytes, E>> + Send + 'static,
    observe: NativeResponsesObserver,
) -> (
    impl Stream<Item = Result<Bytes, E>> + Send + 'static,
    Arc<Mutex<Option<TokenUsage>>>,
) {
    tap_usage_mode(inner, ObservationScope::NativeResponses(observe))
}

fn tap_usage_mode<E: Send + 'static>(
    inner: impl Stream<Item = Result<Bytes, E>> + Send + 'static,
    scope: ObservationScope,
) -> (
    impl Stream<Item = Result<Bytes, E>> + Send + 'static,
    Arc<Mutex<Option<TokenUsage>>>,
) {
    let latest_usage = Arc::new(Mutex::new(None));
    let mut capture = SseUsageCapture::new(Arc::clone(&latest_usage));
    capture.scope = scope;
    (
        UsageTappedStream {
            inner: Box::pin(inner),
            capture,
        },
        latest_usage,
    )
}

pub fn snapshot_tapped_usage(latest_usage: &Arc<Mutex<Option<TokenUsage>>>) -> Option<TokenUsage> {
    latest_usage.lock().ok().and_then(|usage| (*usage).clone())
}

impl<E> Stream for UsageTappedStream<E> {
    type Item = Result<Bytes, E>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.inner.as_mut().poll_next(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Some(Ok(bytes))) => {
                self.capture.feed(&bytes);
                Poll::Ready(Some(Ok(bytes)))
            }
            other => other,
        }
    }
}

impl SseUsageCapture {
    fn new(latest_usage: Arc<Mutex<Option<TokenUsage>>>) -> Self {
        Self {
            scope: ObservationScope::Generic,
            latest_usage,
            lines: ObservationLines::default(),
            pending_event: String::new(),
            has_event: false,
            pending_data: String::new(),
            has_data: false,
            prompt_tokens: None,
            completion_tokens: None,
            reported_total_tokens: None,
            prompt_reported: false,
            completion_reported: false,
            cache_creation_input_tokens: None,
            cache_read_input_tokens: None,
        }
    }

    fn feed(&mut self, chunk: &Bytes) {
        let mut lines = std::mem::take(&mut self.lines);
        lines.feed(chunk, BoundaryRule::Empty, |line| match line {
            ObservationLine::Text(line) => self.process_line(line),
            ObservationLine::Reset => self.reset_pending(),
        });
        self.lines = lines;
    }

    fn process_line(&mut self, line: &str) {
        if line.is_empty() {
            self.finish_event();
            return;
        }

        if let Some(event) = line.strip_prefix("event:") {
            self.pending_event.clear();
            self.pending_event.push_str(event.trim());
            self.has_event = true;
            return;
        }

        if let Some(data) = line.strip_prefix("data:") {
            if self.has_data {
                self.pending_data.push('\n');
            }
            self.pending_data.push_str(data.trim_start());
            self.has_data = true;
        }
    }

    fn reset_pending(&mut self) {
        self.has_event = false;
        self.pending_event.clear();
        if self.pending_event.capacity() > MAX_RETAINED_BUFFER_BYTES {
            self.pending_event = String::new();
        }
        self.has_data = false;
        self.pending_data.clear();
        if self.pending_data.capacity() > MAX_RETAINED_BUFFER_BYTES {
            self.pending_data = String::new();
        }
    }

    fn finish_event(&mut self) {
        if !self.has_event && !self.has_data {
            return;
        }
        self.process_event();
        self.reset_pending();
    }

    fn process_event(&mut self) {
        let data = self.pending_data.as_str();
        if data.is_empty() || data == "[DONE]" {
            return;
        }
        let event = self.has_event.then_some(self.pending_event.as_str());

        // Fast-path skip before allocating a full serde_json::Value DOM on ordinary content deltas.
        match self.scope {
            ObservationScope::NativeResponses(_) => {
                if !matches!(event, Some("response.completed" | "response.incomplete")) {
                    return;
                }
            }
            ObservationScope::Messages => {
                if !matches!(event, Some("message_start" | "message_delta")) {
                    return;
                }
            }
            ObservationScope::Generic => {
                if !data.contains("\"usage\"") {
                    return;
                }
            }
        }

        let is_message_start = event == Some("message_start");
        let is_message_delta = event == Some("message_delta");
        let is_responses_terminal =
            matches!(event, Some("response.completed" | "response.incomplete"));

        let Ok(value) = serde_json::from_str::<Value>(data) else {
            return;
        };

        if let ObservationScope::NativeResponses(observe) = self.scope {
            if is_responses_terminal {
                let (usage, _) = observe(&value["response"]);
                if let Ok(mut latest) = self.latest_usage.lock() {
                    *latest = usage;
                }
            }
            return;
        }
        if matches!(self.scope, ObservationScope::Messages) {
            let raw = if is_message_start {
                &value["message"]["usage"]
            } else if is_message_delta {
                &value["usage"]
            } else {
                return;
            };
            let mut counters = serde_json::Map::new();
            for key in [
                "input_tokens",
                "output_tokens",
                "cache_creation_input_tokens",
                "cache_read_input_tokens",
            ] {
                if let Some(n) = raw[key].as_u64() {
                    counters.insert(key.into(), n.into());
                }
            }
            self.observe_usage(&Value::Object(counters), is_message_start);
            return;
        }

        if is_message_start {
            if let Some(raw) = value
                .get("message")
                .and_then(|message| message.get("usage"))
            {
                self.observe_usage(raw, true);
            }
            return;
        }

        if let Some(raw) = value.get("usage") {
            self.observe_usage(raw, false);
        }
        if let Some(raw) = value
            .get("response")
            .and_then(|response| response.get("usage"))
        {
            self.observe_usage(raw, false);
        }
    }

    fn observe_usage(&mut self, raw: &Value, message_start: bool) {
        let Some(usage) = parse_usage_value(raw) else {
            return;
        };
        if let Some(value) = raw
            .get("prompt_tokens")
            .or_else(|| raw.get("input_tokens"))
            .and_then(Value::as_u64)
        {
            self.prompt_tokens = Some(value);
        }
        if let Some(value) = raw
            .get("completion_tokens")
            .or_else(|| raw.get("output_tokens"))
            .and_then(Value::as_u64)
        {
            self.completion_tokens = Some(value);
        }
        // Totals can include reasoning/tool tokens; an explicit zero is not an absent report.
        // message_start is provisional. A later partial native update without a total uses its counters.
        self.reported_total_tokens = if message_start {
            None
        } else {
            raw.get("total_tokens").and_then(Value::as_u64)
        };
        self.prompt_reported |= raw
            .get("prompt_tokens")
            .or_else(|| raw.get("input_tokens"))
            .and_then(Value::as_u64)
            .is_some();
        // Anthropic's message_start output=0 is provisional, not a completed bill.
        self.completion_reported |= !message_start
            && raw
                .get("completion_tokens")
                .or_else(|| raw.get("output_tokens"))
                .and_then(Value::as_u64)
                .is_some();
        self.merge_usage(usage);
    }

    fn merge_usage(&mut self, usage: TokenUsage) {
        if let Some(value) = usage.cache_creation_input_tokens {
            self.cache_creation_input_tokens = Some(value);
        }
        if let Some(value) = usage.cache_read_input_tokens {
            self.cache_read_input_tokens = Some(value);
        }

        let merged = TokenUsage {
            prompt_tokens: self.prompt_tokens.unwrap_or(usage.prompt_tokens),
            completion_tokens: self.completion_tokens.unwrap_or(usage.completion_tokens),
            total_tokens: self.reported_total_tokens.unwrap_or_else(|| {
                self.prompt_tokens
                    .unwrap_or(usage.prompt_tokens)
                    .saturating_add(self.completion_tokens.unwrap_or(usage.completion_tokens))
            }),
            cache_creation_input_tokens: self.cache_creation_input_tokens,
            cache_read_input_tokens: self.cache_read_input_tokens,
        };

        if let Ok(mut latest_usage) = self.latest_usage.lock() {
            *latest_usage = (self.prompt_reported && self.completion_reported).then_some(merged);
        }
    }
}

fn parse_usage_value(value: &Value) -> Option<TokenUsage> {
    if let Some(output) = value.get("output_tokens").and_then(|entry| entry.as_u64()) {
        let input = value
            .get("input_tokens")
            .and_then(|entry| entry.as_u64())
            .unwrap_or(0);
        let total_tokens = value
            .get("total_tokens")
            .and_then(|entry| entry.as_u64())
            .unwrap_or(input.saturating_add(output));
        return Some(TokenUsage {
            prompt_tokens: input,
            completion_tokens: output,
            total_tokens,
            cache_creation_input_tokens: value
                .get("cache_creation_input_tokens")
                .and_then(|entry| entry.as_u64()),
            cache_read_input_tokens: value
                .get("cache_read_input_tokens")
                .and_then(|entry| entry.as_u64())
                .or_else(|| {
                    value
                        .get("input_tokens_details")
                        .and_then(|details| details.get("cached_tokens"))
                        .and_then(|entry| entry.as_u64())
                }),
        });
    }

    if let (Some(prompt), Some(completion)) = (
        value.get("prompt_tokens").and_then(|entry| entry.as_u64()),
        value
            .get("completion_tokens")
            .and_then(|entry| entry.as_u64()),
    ) {
        let total_tokens = value
            .get("total_tokens")
            .and_then(|entry| entry.as_u64())
            .unwrap_or(prompt.saturating_add(completion));
        return Some(TokenUsage {
            prompt_tokens: prompt,
            completion_tokens: completion,
            total_tokens,
            cache_creation_input_tokens: value
                .get("cache_creation_input_tokens")
                .and_then(|entry| entry.as_u64()),
            cache_read_input_tokens: value
                .get("cache_read_input_tokens")
                .and_then(|entry| entry.as_u64())
                .or_else(|| {
                    value
                        .get("prompt_tokens_details")
                        .and_then(|details| details.get("cached_tokens"))
                        .and_then(|entry| entry.as_u64())
                }),
        });
    }

    None
}

#[cfg(test)]
mod tests;
