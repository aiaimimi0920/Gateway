//! A response-level terminal event, not a text/tool item or HTTP EOF, proves completion.
use serde_json::Value;

use crate::error::GatewayError;
use crate::protocol::sse_parse::SseFrame;
use crate::protocol::stream_error::ProtocolStreamError;

#[derive(Clone, Debug)]
pub(super) enum CompletionError {
    Incomplete,
    InvalidEvent,
    Upstream(&'static str),
}

impl CompletionError {
    fn code(&self) -> &'static str {
        match self {
            Self::Incomplete => "responses_stream_incomplete",
            Self::InvalidEvent => "responses_stream_parse_failed",
            Self::Upstream(_) => "responses_stream_upstream_error",
        }
    }

    fn message(&self) -> &'static str {
        match self {
            Self::Incomplete => {
                "Responses stream ended before response.completed or response.incomplete."
            }
            Self::InvalidEvent => "Responses stream contained an invalid or conflicting event.",
            Self::Upstream(message) => message,
        }
    }

    pub(super) fn protocol(self) -> ProtocolStreamError {
        // Only fixed local text leaves this owner, never provider prose, code or partial output.
        ProtocolStreamError::invalid_data(format!("{}: {}", self.code(), self.message()))
    }

    pub(super) fn gateway(self) -> GatewayError {
        GatewayError::server_error(self.message()).with_code(self.code())
    }
}

#[derive(Default)]
pub(super) struct Completion {
    completed: bool,
}

impl Completion {
    pub(super) fn observe(&mut self, frame: &SseFrame) -> Result<Option<Value>, CompletionError> {
        if frame.data.is_empty() {
            return Ok(None);
        }
        if frame.data == "[DONE]" {
            self.finish()?;
            return Ok(None);
        }
        let payload: Value =
            serde_json::from_str(&frame.data).map_err(|_| CompletionError::InvalidEvent)?;
        let payload_type = payload.get("type").and_then(Value::as_str);
        let event_type = frame
            .event_name
            .as_deref()
            .or(payload_type)
            .unwrap_or_default();
        if frame.event_name.is_some() && payload_type.is_some_and(|kind| kind != event_type) {
            return Err(CompletionError::InvalidEvent);
        }
        match event_type {
            "error" | "response.failed" | "response.cancelled" => {
                return Err(upstream_failure(&payload))
            }
            "response.completed" | "response.incomplete" => {
                let response = payload
                    .get("response")
                    .filter(|value| value.is_object())
                    .ok_or(CompletionError::InvalidEvent)?;
                let expected = if event_type == "response.completed" {
                    "completed"
                } else {
                    "incomplete"
                };
                // The existing reader accepts Chat's tool_calls status. Preserve only
                // that legacy wire shape with an actual completed function-call output.
                let legacy_tools = event_type == "response.completed"
                    && response.get("status").and_then(Value::as_str) == Some("tool_calls")
                    && response
                        .get("output")
                        .and_then(Value::as_array)
                        .is_some_and(|items| {
                            items.iter().any(|item| {
                                matches!(
                                    item.get("type").and_then(Value::as_str),
                                    Some("function_call" | "custom_tool_call")
                                )
                            })
                        });
                if response
                    .get("status")
                    .is_some_and(|value| value.as_str() != Some(expected))
                    && !legacy_tools
                {
                    return Err(CompletionError::InvalidEvent);
                }
                self.completed = true;
            }
            _ if payload.get("error").is_some_and(|error| !error.is_null()) => {
                return Err(upstream_failure(&payload));
            }
            _ => {}
        }
        Ok(Some(payload))
    }

    /// Zero-DOM-allocation streaming fast path for `CompletionStream`.
    /// Validates full JSON syntax on every SSE frame while materializing a heap
    /// `serde_json::Value` only on terminal or error frames.
    pub(super) fn observe_streaming(&mut self, frame: &SseFrame) -> Result<(), CompletionError> {
        if frame.data.is_empty() {
            return Ok(());
        }
        if frame.data == "[DONE]" {
            return self.finish();
        }
        let probe = probe_stream_frame(&frame.data)?;
        let payload_type = probe.kind.as_deref();
        let event_type = frame
            .event_name
            .as_deref()
            .or(payload_type)
            .unwrap_or_default();
        if frame.event_name.is_some() && payload_type.is_some_and(|kind| kind != event_type) {
            return Err(CompletionError::InvalidEvent);
        }
        if matches!(
            event_type,
            "error"
                | "response.failed"
                | "response.cancelled"
                | "response.completed"
                | "response.incomplete"
        ) || probe.has_non_null_error
        {
            return self.observe(frame).map(|_| ());
        }
        Ok(())
    }

    pub(super) fn finish(&self) -> Result<(), CompletionError> {
        if self.completed {
            Ok(())
        } else {
            Err(CompletionError::Incomplete)
        }
    }
}

fn upstream_failure(payload: &Value) -> CompletionError {
    let error = payload
        .get("error")
        .filter(|value| !value.is_null())
        .or_else(|| payload.pointer("/response/error"));
    let code = error
        .and_then(|e| e.get("code").or_else(|| e.get("type")))
        .and_then(Value::as_str);
    // Exact structured-code compatibility only. Arbitrary prose must not grant a health category;
    // these labels preserve existing classifiers without changing GatewayError/replay policy.
    CompletionError::Upstream(match code {
        Some("invalid_api_key" | "invalid_token" | "authentication_error" | "unauthorized") => {
            "Responses upstream stream failed (credential_invalid)."
        }
        Some("token_expired" | "expired_token" | "session_expired") => {
            "Responses upstream stream failed (token_expired)."
        }
        Some("model_not_found" | "model_not_supported" | "unsupported_model") => {
            "Responses upstream stream failed (model_unsupported)."
        }
        Some(
            "insufficient_quota"
            | "quota_exceeded"
            | "quota_exhausted"
            | "billing_hard_limit_reached",
        ) => "Responses upstream stream failed (quota_exhausted).",
        Some("rate_limit_exceeded" | "rate_limit_error" | "rate_limited" | "too_many_requests") => {
            "Responses upstream stream failed (rate_limited)."
        }
        Some(
            "content_filter"
            | "content_policy_violation"
            | "safety_violation"
            | "content_filter_error",
        ) => "Responses upstream stream failed (content_filter).",
        _ => "Responses upstream stream failed before completion.",
    })
}

struct StreamFrameProbe<'a> {
    kind: Option<std::borrow::Cow<'a, str>>,
    has_non_null_error: bool,
}

enum OptionalStringField<'a> {
    Str(std::borrow::Cow<'a, str>),
    NonString,
}

impl<'de> serde::Deserialize<'de> for OptionalStringField<'de> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = OptionalStringField<'de>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("any JSON value")
            }
            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                v: &'de str,
            ) -> Result<Self::Value, E> {
                Ok(OptionalStringField::Str(std::borrow::Cow::Borrowed(v)))
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(OptionalStringField::Str(std::borrow::Cow::Owned(
                    v.to_owned(),
                )))
            }
            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(OptionalStringField::Str(std::borrow::Cow::Owned(v)))
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(OptionalStringField::NonString)
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(OptionalStringField::NonString)
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(OptionalStringField::NonString)
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(OptionalStringField::NonString)
            }
            fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(OptionalStringField::NonString)
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(OptionalStringField::NonString)
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                while seq.next_element::<NonNullJsonFlag>()?.is_some() {}
                Ok(OptionalStringField::NonString)
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                consume_object(&mut map)?;
                Ok(OptionalStringField::NonString)
            }
        }
        deserializer.deserialize_any(V)
    }
}

struct NonNullJsonFlag(bool);

impl<'de> serde::Deserialize<'de> for NonNullJsonFlag {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // IgnoredAny skips checks (e.g. Unicode escapes and number range) that Value
        // performs. Visit each value without materializing a DOM.
        struct Validate;
        impl<'de> serde::de::Visitor<'de> for Validate {
            type Value = NonNullJsonFlag;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a valid JSON value")
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(NonNullJsonFlag(true))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(NonNullJsonFlag(true))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(NonNullJsonFlag(true))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(NonNullJsonFlag(true))
            }
            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(NonNullJsonFlag(true))
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(NonNullJsonFlag(false))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                while seq.next_element::<NonNullJsonFlag>()?.is_some() {}
                Ok(NonNullJsonFlag(true))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                consume_object(&mut map)?;
                Ok(NonNullJsonFlag(true))
            }
        }
        deserializer.deserialize_any(Validate)
    }
}

fn consume_object<'de, A: serde::de::MapAccess<'de>>(map: &mut A) -> Result<(), A::Error> {
    while map.next_entry::<String, NonNullJsonFlag>()?.is_some() {}
    Ok(())
}

impl<'de> serde::Deserialize<'de> for StreamFrameProbe<'de> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ProbeVisitor;
        impl<'de> serde::de::Visitor<'de> for ProbeVisitor {
            type Value = StreamFrameProbe<'de>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("any valid JSON frame")
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                while seq.next_element::<NonNullJsonFlag>()?.is_some() {}
                Ok(StreamFrameProbe {
                    kind: None,
                    has_non_null_error: false,
                })
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut kind = None;
                let mut has_non_null_error = false;
                while let Some(key) = map.next_key::<std::borrow::Cow<'de, str>>()? {
                    match key.as_ref() {
                        "type" => {
                            kind = match map.next_value::<OptionalStringField<'de>>()? {
                                OptionalStringField::Str(s) => Some(s),
                                OptionalStringField::NonString => None,
                            };
                        }
                        "error" => {
                            has_non_null_error = map.next_value::<NonNullJsonFlag>()?.0;
                        }
                        _ => {
                            map.next_value::<NonNullJsonFlag>()?;
                        }
                    }
                }
                Ok(StreamFrameProbe {
                    kind,
                    has_non_null_error,
                })
            }
        }
        deserializer.deserialize_any(ProbeVisitor)
    }
}

fn probe_stream_frame(raw: &str) -> Result<StreamFrameProbe<'_>, CompletionError> {
    serde_json::from_str::<StreamFrameProbe<'_>>(raw).map_err(|_| CompletionError::InvalidEvent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observe_streaming_matches_full_value_semantics_on_delta_conflict_and_terminal_frames() {
        let mut completion = Completion::default();
        let delta = SseFrame {
            event_name: Some("response.output_text.delta".to_owned()),
            data: r#"{"type":"response.output_text.delta","delta":"hello","error":null}"#
                .to_owned(),
        };
        assert!(completion.observe_streaming(&delta).is_ok());
        assert!(completion.finish().is_err());

        let conflict = SseFrame {
            event_name: Some("response.output_text.delta".to_owned()),
            data: r#"{"type":"response.completed","response":{"status":"completed"}}"#.to_owned(),
        };
        assert!(matches!(
            completion.observe_streaming(&conflict),
            Err(CompletionError::InvalidEvent)
        ));

        let malformed = SseFrame {
            event_name: None,
            data: r#"{"type":"response.output_text.delta","delta":"unterminated"#.to_owned(),
        };
        assert!(matches!(
            completion.observe_streaming(&malformed),
            Err(CompletionError::InvalidEvent)
        ));

        let embedded_err = SseFrame {
            event_name: Some("response.in_progress".to_owned()),
            data: r#"{"type":"response.in_progress","error":{"code":"rate_limit_exceeded"}}"#
                .to_owned(),
        };
        assert!(matches!(
            completion.observe_streaming(&embedded_err),
            Err(CompletionError::Upstream(_))
        ));

        let done_event = SseFrame {
            event_name: Some("response.completed".to_owned()),
            data: r#"{"type":"response.completed","response":{"id":"r1","status":"completed"}}"#
                .to_owned(),
        };
        assert!(completion.observe_streaming(&done_event).is_ok());
        assert!(completion.finish().is_ok());
    }

    #[test]
    fn streaming_and_buffered_validate_nested_json_values_equally() {
        for (raw, valid) in [
            (
                r#"{"type":"response.output_text.delta","metadata":{"labels":["\ud83d\ude00",42]}}"#,
                true,
            ),
            (
                r#"{"type":"response.output_text.delta","metadata":{"labels":["\ud800"]}}"#,
                false,
            ),
            (
                r#"{"type":"response.output_text.delta","metadata":{"labels":[1e1000]}}"#,
                false,
            ),
        ] {
            let frame = SseFrame {
                event_name: None,
                data: raw.to_owned(),
            };
            assert_eq!(Completion::default().observe(&frame).is_ok(), valid);
            assert_eq!(
                Completion::default().observe_streaming(&frame).is_ok(),
                valid
            );
        }
    }
}
