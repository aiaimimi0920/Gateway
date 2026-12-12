//! Native body regression tests use only the loopback ASB fixture and fake credentials.
use super::{delta, done, fixture::Server, note, payload, request, tool_lifecycle};
use crate::{
    protocol::{canonical::CanonicalRelayRequest, stream_error::StreamError},
    upstream::{
        dots::{state::CAPACITY, Runtime},
        response_types::UpstreamStreamingResponse,
    },
};
use bytes::Bytes;
use futures::{Stream, StreamExt};
use serde_json::{json, Value};
use std::{pin::Pin, time::Duration};

type Native = Pin<Box<dyn Stream<Item = Result<Bytes, StreamError<rquest::Error>>> + Send>>;

fn streaming_request(responses: bool, summary: bool) -> CanonicalRelayRequest {
    if responses {
        let mut body = request(false).raw_body;
        body["stream"] = json!(true);
        if summary {
            body["reasoning"] = json!({"summary":"auto"});
        }
        crate::protocol::responses::normalize_responses(body).unwrap()
    } else {
        crate::protocol::openai::normalize_chat_completions(json!({
            "model":"fixture-model","stream":true,
            "messages":[{"role":"user","content":"hello"}]
        }))
        .unwrap()
    }
}

async fn open(runtime: &Runtime, server: &Server, request: &CanonicalRelayRequest) -> Native {
    let response = super::with_caller(runtime.execute_stream_at(
        &rquest::Client::builder().no_proxy().build().unwrap(),
        Duration::from_secs(10),
        "account-stream-fixture",
        &payload(),
        request,
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    let UpstreamStreamingResponse::NativeEvents(stream) = response.split_native_usage().0 else {
        panic!("Dots must retain classified native stream errors");
    };
    stream
}

async fn next(stream: &mut Native) -> Option<Result<Value, StreamError<rquest::Error>>> {
    tokio::time::timeout(Duration::from_secs(3), stream.next())
        .await
        .expect("fixture stream produced its next event within the bounded wait")
        .map(|frame| {
            frame.map(|bytes| {
                let text = std::str::from_utf8(&bytes).unwrap();
                let data = text
                    .lines()
                    .find_map(|line| line.strip_prefix("data: "))
                    .expect("native SSE data line");
                if data == "[DONE]" {
                    json!({"type":"[DONE]"})
                } else {
                    serde_json::from_str(data).unwrap()
                }
            })
        })
}

async fn through_text(stream: &mut Native, text: &str) -> Vec<Value> {
    let mut frames = Vec::new();
    for _ in 0..16 {
        let frame = next(stream).await.expect("text before EOF").unwrap();
        let is_text = (frame["type"] == "response.output_text.delta" && frame["delta"] == text)
            || frame
                .pointer("/choices/0/delta/content")
                .is_some_and(|v| v == text);
        frames.push(frame);
        if is_text {
            return frames;
        }
    }
    panic!("expected visible text delta");
}

async fn rest(stream: &mut Native) -> (Vec<Value>, Option<StreamError<rquest::Error>>) {
    let mut frames = Vec::new();
    for _ in 0..256 {
        match next(stream).await {
            Some(Ok(frame)) => frames.push(frame),
            Some(Err(error)) => {
                assert!(
                    next(stream).await.is_none(),
                    "error must terminate this body"
                );
                return (frames, Some(error));
            }
            None => return (frames, None),
        }
    }
    panic!("fixture emitted too many native frames");
}

fn no_completion(frames: &[Value]) {
    for frame in frames {
        let kind = frame["type"].as_str().unwrap_or("");
        assert_ne!(kind, "response.completed");
        assert_ne!(kind, "[DONE]");
        assert!(!kind.ends_with(".done"), "no completed item on failure");
        assert!(frame
            .pointer("/choices/0/finish_reason")
            .is_none_or(Value::is_null));
    }
}

fn summary_event(kind: &str, text: Option<&str>) -> Value {
    let mut params = json!({
        "threadId":"thread-fixture","turnId":"turn-fixture",
        "itemId":"reasoning-fixture","summaryIndex":7
    });
    if let Some(text) = text {
        params["delta"] = json!(text);
    }
    note(kind, params)
}

#[tokio::test]
async fn dots_native_text_is_visible_before_the_fixture_emits_terminal() {
    for responses in [false, true] {
        let server = Server::start(vec![vec![delta("visible before terminal")]], false).await;
        let runtime = Runtime::default();
        let mut request = streaming_request(responses, false);
        request.requested_model = Some("public-alias".into());
        let mut stream = open(&runtime, &server, &request).await;
        // The fixture has not emitted any terminal event, so buffered replay cannot pass.
        let mut frames = through_text(&mut stream, "visible before terminal").await;
        no_completion(&frames);
        if responses {
            assert_eq!(frames[0]["type"], "response.created");
            assert_eq!(frames[1]["type"], "response.in_progress");
        } else {
            assert_eq!(frames[0]["choices"][0]["delta"]["role"], "assistant");
        }
        assert!(runtime.pending.lock().unwrap().is_empty());
        server.emit(vec![done()]);
        let (tail, error) = rest(&mut stream).await;
        assert!(error.is_none());
        frames.extend(tail);
        let prewarm = server
            .seen()
            .into_iter()
            .find(|(_, body)| body["method"].as_str().unwrap().ends_with("/Prewarm"))
            .unwrap()
            .1;
        assert_eq!(prewarm["request"]["model"], "fixture-model");
        if responses {
            assert!(frames
                .iter()
                .filter_map(|frame| frame.get("response"))
                .all(|response| response["model"] == "public-alias"));
            let completed = frames.last().unwrap();
            assert_eq!(completed["type"], "response.completed");
            assert_eq!(completed["response"]["id"], frames[0]["response"]["id"]);
            assert_eq!(
                completed["response"]["created_at"],
                frames[0]["response"]["created_at"]
            );
            assert_eq!(
                completed["response"]["output"][0]["content"][0]["text"],
                "visible before terminal"
            );
        } else {
            assert_eq!(frames.last().unwrap()["type"], "[DONE]");
            let chunks = &frames[..frames.len() - 1];
            assert!(chunks.iter().all(|frame| frame["id"] == chunks[0]["id"]));
            assert!(chunks.iter().all(|frame| frame["model"] == "public-alias"));
            assert_eq!(
                chunks.last().unwrap()["choices"][0]["finish_reason"],
                "stop"
            );
        }
    }
}

#[tokio::test]
async fn dots_native_late_rpc_error_never_emits_completion_in_either_protocol() {
    for responses in [false, true] {
        let server = Server::start(vec![vec![delta("partial answer")]], false).await;
        let runtime = Runtime::default();
        let mut stream = open(&runtime, &server, &streaming_request(responses, false)).await;
        let mut frames = through_text(&mut stream, "partial answer").await;
        server.emit(vec![note(
            "error",
            json!({
                "threadId":"thread-fixture","turnId":"turn-fixture","willRetry":false,
                "error":{"code":"RESOURCE_EXHAUSTED","message":"fixture late quota"}
            }),
        )]);
        let (tail, error) = rest(&mut stream).await;
        frames.extend(tail);
        no_completion(&frames);
        let Some(StreamError::Protocol(error)) = error else {
            panic!("late upstream error must stay classified");
        };
        let classified = error.gateway_error().unwrap();
        assert_eq!(classified.http_status, Some(429));
        assert!(!classified.retryable);
        assert!(runtime.pending.lock().unwrap().is_empty());
        server.wait_for("InterruptTurn").await;
    }
}

#[tokio::test]
async fn dots_native_body_drop_interrupts_and_releases_capacity_even_before_first_poll() {
    for poll_text in [false, true] {
        let server = Server::start(vec![vec![delta("started")]], false).await;
        let runtime = Runtime::default();
        let mut stream = open(&runtime, &server, &streaming_request(true, false)).await;
        assert_eq!(runtime.slots.available_permits(), CAPACITY - 1);
        if poll_text {
            no_completion(&through_text(&mut stream, "started").await);
        }
        drop(stream);
        server.wait_for("InterruptTurn").await;
        let _all = tokio::time::timeout(
            Duration::from_secs(3),
            runtime.slots.clone().acquire_many_owned(CAPACITY as u32),
        )
        .await
        .expect("body cancellation released all capacity after interrupt")
        .unwrap();
        assert!(runtime.pending.lock().unwrap().is_empty());
        assert_eq!(
            server
                .methods()
                .iter()
                .filter(|name| *name == "AddUserMessage")
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn dots_native_summary_part_reserves_order_and_raw_reasoning_never_leaks() {
    for enabled in [false, true] {
        let server = Server::start(vec![vec![]], false).await;
        let runtime = Runtime::default();
        let mut stream = open(&runtime, &server, &streaming_request(true, enabled)).await;
        server.emit(vec![
            summary_event("itemReasoningSummaryPartAdded", None),
            delta("public answer"),
            summary_event("itemReasoningTextDelta", Some("RAW_REASONING_SECRET")),
            summary_event("itemReasoningSummaryTextDelta", Some("public summary")),
            note(
                "itemCompleted",
                json!({"threadId":"thread-fixture","turnId":"turn-fixture",
                "item":{"reasoning":{"id":"reasoning-fixture","text":"RAW_COMPLETED_SECRET"}}}),
            ),
            done(),
        ]);
        let (frames, error) = rest(&mut stream).await;
        assert!(error.is_none());
        let serialized = serde_json::to_string(&frames).unwrap();
        assert!(!serialized.contains("RAW_REASONING_SECRET"));
        assert!(!serialized.contains("RAW_COMPLETED_SECRET"));
        let output = frames.last().unwrap()["response"]["output"]
            .as_array()
            .unwrap();
        let added: Vec<_> = frames
            .iter()
            .filter(|frame| frame["type"] == "response.output_item.added")
            .collect();
        if enabled {
            assert_eq!(output.len(), 2);
            assert_eq!(added[0]["item"]["type"], "reasoning");
            assert_eq!(added[0]["output_index"], 0);
            assert_eq!(added[1]["item"]["type"], "message");
            assert_eq!(added[1]["output_index"], 1);
            assert_eq!(
                output[0]["summary"],
                json!([{"type":"summary_text","text":"public summary"}])
            );
            assert_eq!(output[1]["content"][0]["text"], "public answer");
            let parts: Vec<_> = frames
                .iter()
                .filter(|frame| frame["type"] == "response.reasoning_summary_part.added")
                .collect();
            assert_eq!(parts.len(), 1);
            assert_eq!(parts[0]["summary_index"], 0);
            assert_eq!(parts[0]["item_id"], output[0]["id"]);
        } else {
            assert_eq!(output.len(), 1);
            assert_eq!(output[0]["type"], "message");
            assert!(!serialized.contains("public summary"));
            assert!(!serialized.contains("reasoning_summary"));
        }
    }
}

#[tokio::test]
async fn dots_native_summary_only_turn_completes_without_fabricated_answer_text() {
    let server = Server::start(
        vec![vec![
            summary_event("itemReasoningSummaryPartAdded", None),
            summary_event("itemReasoningSummaryTextDelta", Some("summary only")),
            done(),
        ]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut stream = open(&runtime, &server, &streaming_request(true, true)).await;
    let (frames, error) = rest(&mut stream).await;
    assert!(error.is_none());
    assert!(frames
        .iter()
        .all(|frame| frame["type"] != "response.output_text.delta"));
    let final_response = &frames.last().unwrap()["response"];
    assert_eq!(final_response["status"], "completed");
    assert_eq!(final_response["output"].as_array().unwrap().len(), 1);
    assert_eq!(final_response["output"][0]["type"], "reasoning");
    assert_eq!(
        final_response["output"][0]["summary"][0]["text"],
        "summary only"
    );
}

#[tokio::test]
async fn dots_native_same_record_error_after_terminal_flag_cannot_complete() {
    for responses in [false, true] {
        let server = Server::start(vec![vec![delta("partial answer")]], false).await;
        let runtime = Runtime::default();
        let mut stream = open(&runtime, &server, &streaming_request(responses, false)).await;
        let mut frames = through_text(&mut stream, "partial answer").await;
        let mut combined = done();
        // With sorted notification keys this is processed after turnCompleted.
        combined["result"]["notification"]["zzz"] = json!({});
        server.emit(vec![combined]);
        let (tail, error) = rest(&mut stream).await;
        frames.extend(tail);
        no_completion(&frames);
        let Some(StreamError::Protocol(error)) = error else {
            panic!("malformed notification must terminate the public body");
        };
        assert_eq!(
            error.gateway_error().unwrap().code.as_deref(),
            Some("dots_event_invalid")
        );
        assert!(runtime.pending.lock().unwrap().is_empty());
        assert_eq!(runtime.slots.available_permits(), CAPACITY);
    }
}

#[tokio::test]
async fn dots_native_chat_usage_is_opt_in_and_never_invents_unknown_counts() {
    for include_usage in [None, Some(false), Some(true)] {
        for known in [false, true] {
            let mut events = vec![delta("usage answer")];
            if known {
                events.push(note(
                    "threadTokenUsageUpdated",
                    json!({
                        "threadId":"thread-fixture","turnId":"turn-fixture",
                        "tokenUsage":{"last":{"inputTokens":7,"outputTokens":3,"totalTokens":10}}
                    }),
                ));
            }
            events.push(done());
            let server = Server::start(vec![events], false).await;
            let runtime = Runtime::default();
            let mut request = streaming_request(false, false);
            if let Some(include) = include_usage {
                request.raw_body["stream_options"] = json!({"include_usage":include});
            }
            let mut stream = open(&runtime, &server, &request).await;
            let (frames, error) = rest(&mut stream).await;
            assert!(error.is_none());
            assert_eq!(frames.last().unwrap()["type"], "[DONE]");
            let usage_chunks: Vec<_> = frames
                .iter()
                .filter(|frame| frame.get("choices") == Some(&json!([])))
                .collect();
            if include_usage == Some(true) {
                assert_eq!(usage_chunks.len(), 1);
                let usage = &usage_chunks[0]["usage"];
                if known {
                    assert_eq!(usage["prompt_tokens"], 7);
                    assert_eq!(usage["completion_tokens"], 3);
                    assert_eq!(usage["total_tokens"], 10);
                } else {
                    assert!(usage.is_null());
                }
            } else {
                assert!(usage_chunks.is_empty());
                assert!(frames.iter().all(|frame| frame.get("usage").is_none()));
            }
        }
    }
}

#[tokio::test]
async fn dots_native_tool_pause_commits_only_when_the_last_terminal_frame_is_consumed() {
    for responses in [false, true] {
        let mut body = streaming_request(responses, false).raw_body;
        let declaration = request(true).raw_body["tools"].clone();
        body["tools"] = if responses {
            declaration
        } else {
            let mut function = declaration[0].clone();
            function.as_object_mut().unwrap().remove("type");
            json!([{"type":"function","function":function}])
        };
        let request = if responses {
            crate::protocol::responses::normalize_responses(body).unwrap()
        } else {
            crate::protocol::openai::normalize_chat_completions(body).unwrap()
        };
        for consume_terminal in [false, true] {
            let server = Server::start(
                vec![vec![
                    tool_lifecycle("itemStarted", "gateway_tool_0"),
                    super::tool("c"),
                ]],
                false,
            )
            .await;
            let runtime = Runtime::default();
            let slots = runtime.slots.clone();
            let mut stream = open(&runtime, &server, &request).await;
            let mut reached_boundary = false;
            for _ in 0..16 {
                let frame = next(&mut stream).await.expect("tool pause frame").unwrap();
                assert_ne!(frame["type"], "response.completed");
                assert_ne!(frame["type"], "[DONE]");
                if (responses && frame["type"] == "response.output_item.done")
                    || (!responses && frame["choices"][0]["finish_reason"] == "tool_calls")
                {
                    reached_boundary = true;
                    break;
                }
            }
            assert!(
                reached_boundary,
                "tool pause reached its pre-terminal frame"
            );
            assert!(runtime.pending.lock().unwrap().is_empty());
            if consume_terminal {
                let terminal = next(&mut stream)
                    .await
                    .expect("last terminal frame")
                    .unwrap();
                assert_eq!(
                    terminal["type"],
                    if responses {
                        "response.completed"
                    } else {
                        "[DONE]"
                    }
                );
                assert_eq!(runtime.pending.lock().unwrap().len(), 1);
                drop(stream);
                tokio::task::yield_now().await;
                assert_eq!(runtime.pending.lock().unwrap().len(), 1);
                assert_eq!(slots.available_permits(), CAPACITY - 1);
                assert!(!server.methods().iter().any(|name| name == "InterruptTurn"));
                // Only dropping the owner now cancels the resumable pending tool turn.
                drop(runtime);
            } else {
                drop(stream);
                assert!(runtime.pending.lock().unwrap().is_empty());
            }
            server.wait_for("InterruptTurn").await;
            let _all = tokio::time::timeout(
                Duration::from_secs(3),
                slots.acquire_many_owned(CAPACITY as u32),
            )
            .await
            .expect("tool pause cancellation released all capacity")
            .unwrap();
        }
    }
}
