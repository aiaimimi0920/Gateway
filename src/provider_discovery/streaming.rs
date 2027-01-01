//! Bounded standard SSE discovery. A successful HTTP status or partial text alone
//! cannot establish protocol support. Never persist upstream event contents.
use super::{registry, DiscoveredProtocol as P};
use crate::protocol::stream_decode::{BoundedSseDecoder, DecodeStep};
use futures::StreamExt;
use serde_json::Value;

const BODY_LIMIT: usize = 1_048_576;
const FRAME_LIMIT: usize = 65_536;

pub(super) fn supports(protocol: P) -> bool {
    matches!(protocol, P::ChatCompletions | P::Responses | P::Messages)
}

#[derive(Default)]
struct Evidence {
    text: bool,
    finished: bool,
}

enum Outcome {
    More,
    Complete,
    Invalid,
    Restricted,
    TooSmall,
}

fn nonempty(value: &Value) -> bool {
    value.as_str().is_some_and(|s| !s.trim().is_empty())
}

impl Evidence {
    fn frame(&mut self, protocol: P, frame: &crate::protocol::sse_parse::SseFrame) -> Outcome {
        let failure_event = matches!(
            frame.event_name.as_deref(),
            Some("error" | "response.failed" | "response.incomplete")
        );
        if frame.data == "[DONE]" {
            return if !failure_event && protocol == P::ChatCompletions && self.text && self.finished
            {
                Outcome::Complete
            } else {
                Outcome::Invalid
            };
        }
        let Ok(body) = serde_json::from_str::<Value>(&frame.data) else {
            return Outcome::Invalid;
        };
        if super::failure::client_restricted_json(&body) {
            return Outcome::Restricted;
        }
        if super::failure::request_too_small_json(&body) {
            return Outcome::TooSmall;
        }
        let kind = body
            .get("type")
            .and_then(Value::as_str)
            .or(frame.event_name.as_deref())
            .unwrap_or_default();
        if failure_event
            || body.get("error").is_some_and(|v| !v.is_null())
            || matches!(kind, "error" | "response.failed" | "response.incomplete")
        {
            return Outcome::Invalid;
        }
        match protocol {
            P::ChatCompletions => {
                self.text |= body
                    .pointer("/choices/0/delta/content")
                    .is_some_and(nonempty);
                self.finished |= body
                    .pointer("/choices/0/finish_reason")
                    .and_then(Value::as_str)
                    .is_some_and(|s| matches!(s, "stop" | "length"));
            }
            P::Responses => {
                if kind == "response.output_text.delta" {
                    self.text |= body.get("delta").is_some_and(nonempty);
                }
                if kind == "response.completed" {
                    let response = &body["response"];
                    return if response["status"] == "completed"
                        && (self.text || registry::has_reply(protocol, response))
                        && response.get("error").is_none_or(Value::is_null)
                    {
                        Outcome::Complete
                    } else {
                        Outcome::Invalid
                    };
                }
            }
            P::Messages => {
                if kind == "content_block_delta" && body["delta"]["type"] == "text_delta" {
                    self.text |= body.pointer("/delta/text").is_some_and(nonempty);
                }
                if kind == "message_stop" {
                    return if self.text {
                        Outcome::Complete
                    } else {
                        Outcome::Invalid
                    };
                }
            }
            _ => return Outcome::Invalid,
        }
        Outcome::More
    }
}

pub(super) enum StreamEvidence {
    Supported,
    Invalid,
    ClientRestricted,
    RequestTooSmall,
}

pub(super) async fn has_reply(
    response: rquest::Response,
    protocol: P,
) -> anyhow::Result<StreamEvidence> {
    if !response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(';')
                .next()
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("text/event-stream"))
        })
    {
        return Ok(match super::transport::read_json(response).await {
            Ok(body) if super::failure::client_restricted_json(&body) => {
                StreamEvidence::ClientRestricted
            }
            Ok(body) if super::failure::request_too_small_json(&body) => {
                StreamEvidence::RequestTooSmall
            }
            _ => StreamEvidence::Invalid,
        });
    }
    let mut decoder = BoundedSseDecoder::new_strict(FRAME_LIMIT);
    let mut evidence = Evidence::default();
    let mut bytes = 0usize;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        bytes = bytes.saturating_add(chunk.len());
        if bytes > BODY_LIMIT {
            return Ok(StreamEvidence::Invalid);
        }
        decoder.push_chunk(chunk);
        loop {
            match decoder.decode_next() {
                DecodeStep::NeedInput => break,
                DecodeStep::Error(_) => return Ok(StreamEvidence::Invalid),
                DecodeStep::Frame(frame) => match evidence.frame(protocol, &frame) {
                    Outcome::More => {}
                    Outcome::Complete => return Ok(StreamEvidence::Supported),
                    Outcome::Invalid => return Ok(StreamEvidence::Invalid),
                    Outcome::Restricted => return Ok(StreamEvidence::ClientRestricted),
                    Outcome::TooSmall => return Ok(StreamEvidence::RequestTooSmall),
                },
            }
        }
    }
    // EOF without the protocol's terminal event is not evidence of success.
    Ok(StreamEvidence::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{http::StatusCode, response::IntoResponse, routing::post, Json, Router};
    use serde_json::json;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    const COMPLETED: &str = concat!(
        "data: {\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}\n\n",
        "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n",
    );

    #[tokio::test]
    async fn responses_stream_only_discovery_and_rejected_access() {
        for (denied, sse, expected) in [
            (false, COMPLETED, true),
            (
                false,
                "data: {\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}\n\n",
                false,
            ),
            (false, "data: {\"type\":\"response.failed\"}\n\n", false),
            (
                false,
                "data: {\"type\":\"error\",\"error\":{\"code\":\"client_not_allowed\"}}\n\n",
                false,
            ),
            (true, COMPLETED, false),
        ] {
            let calls = Arc::new(AtomicUsize::new(0));
            let stream_calls = Arc::clone(&calls);
            let router = Router::new().route("/v1/responses", post(move |headers: axum::http::HeaderMap, Json(body): Json<Value>| {
                let stream_calls = Arc::clone(&stream_calls);
                async move {
                    if body["stream"] == true {
                        stream_calls.fetch_add(1, Ordering::Relaxed);
                        assert_eq!(headers["accept"], "text/event-stream");
                        return ([("content-type", "text/event-stream")], sse).into_response();
                    }
                    if denied {
                        return (StatusCode::FORBIDDEN, Json(json!({"error":{"code":"client_not_allowed","message":"private"}}))).into_response();
                    }
                    (StatusCode::BAD_REQUEST, Json(json!({"error":{"code":"stream_required"}}))).into_response()
                }
            }));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
            let result =
                super::super::discover_with_models(&base, "fixture-key", &["fixture".into()]).await;
            server.abort();
            let _ = server.await;
            assert_eq!(result.is_ok(), expected);
            assert_eq!(calls.load(Ordering::Relaxed), usize::from(!denied));
            if let Ok(discovery) = result {
                assert_eq!(discovery.protocol, P::Responses);
                let probe = discovery
                    .probes
                    .iter()
                    .find(|p| p.protocol == P::Responses)
                    .unwrap();
                assert_eq!(probe.attempts.len(), 2);
                assert!(!probe.attempts[0].streaming);
                assert!(probe.attempts[1].streaming);
                assert_eq!(probe.attempts[1].status, "supported");
            } else if denied || sse.contains("client_not_allowed") {
                let error = result.unwrap_err().to_string();
                assert!(error.contains("client_restricted"));
                assert!(!error.contains("private"));
            }
        }
    }

    #[test]
    fn failure_events_cannot_be_overridden_by_success_data() {
        let mut evidence = Evidence {
            text: true,
            finished: true,
        };
        for (protocol, event, data) in [
            (P::ChatCompletions, "error", "[DONE]"),
            (
                P::Responses,
                "response.failed",
                r#"{"type":"response.completed","response":{"status":"completed"}}"#,
            ),
        ] {
            let frame = crate::protocol::sse_parse::SseFrame {
                event_name: Some(event.into()),
                data: data.into(),
            };
            assert!(matches!(evidence.frame(protocol, &frame), Outcome::Invalid));
        }
    }

    #[test]
    fn chat_and_messages_require_text_and_terminal() {
        for (protocol, frames) in [
            (
                P::ChatCompletions,
                vec![
                    r#"{"choices":[{"delta":{"content":"OK"},"finish_reason":null}]}"#,
                    r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#,
                    "[DONE]",
                ],
            ),
            (
                P::Messages,
                vec![
                    r#"{"type":"content_block_delta","delta":{"type":"text_delta","text":"OK"}}"#,
                    r#"{"type":"message_stop"}"#,
                ],
            ),
        ] {
            let mut evidence = Evidence::default();
            for (index, data) in frames.iter().enumerate() {
                let frame = crate::protocol::sse_parse::SseFrame {
                    event_name: None,
                    data: (*data).to_owned(),
                };
                let outcome = evidence.frame(protocol, &frame);
                assert!(if index == frames.len() - 1 {
                    matches!(outcome, Outcome::Complete)
                } else {
                    matches!(outcome, Outcome::More)
                });
            }
        }
    }
}
