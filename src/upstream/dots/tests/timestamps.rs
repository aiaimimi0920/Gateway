//! Sanitized ASB lifecycle shapes from the live text probe; no private message data.
use super::*;
use crate::upstream::{dots::events::Events, response_types::UpstreamStreamingResponse};
use futures::StreamExt;
use std::collections::HashMap;

fn parser() -> Events {
    Events::new(
        "thread-fixture".into(),
        "turn-fixture".into(),
        "fixture-model",
        HashMap::new(),
        &json!({}),
    )
    .unwrap()
}

fn lifecycle(kind: &str, mut item: Value) -> Value {
    item["startedAtMs"] = json!("1796867150000");
    if kind == "itemCompleted" {
        item["completedAtMs"] = json!("1796867151000");
    }
    note(
        kind,
        json!({"threadId":"thread-fixture","turnId":"turn-fixture","item":item}),
    )
}

fn round() -> Vec<Value> {
    vec![
        lifecycle(
            "itemStarted",
            json!({"userMessage":{"id":"user","content":[]}}),
        ),
        lifecycle(
            "itemCompleted",
            json!({"userMessage":{"id":"user","content":[]}}),
        ),
        lifecycle("itemStarted", json!({"reasoning":{"id":"reasoning"}})),
        lifecycle("itemCompleted", json!({"reasoning":{"id":"reasoning"}})),
        lifecycle(
            "itemStarted",
            json!({"agentMessage":{"id":"message-fixture","text":""}}),
        ),
        delta("DOTS_OK"),
        lifecycle(
            "itemCompleted",
            json!({"agentMessage":{"id":"message-fixture","text":"DOTS_OK"}}),
        ),
        done(),
    ]
}

#[test]
fn dots_lifecycle_timestamps_preserve_text_and_require_real_terminal() {
    let mut parser = parser();
    for event in round().into_iter().take(7) {
        parser.accept(event).unwrap();
        assert!(!parser.complete);
    }
    assert_eq!(parser.answer().text, "DOTS_OK");
    parser.accept(done()).unwrap();
    assert!(parser.complete);
    assert_eq!(parser.answer().finish_reason.as_deref(), Some("stop"));
    assert!(parser.answer().usage.is_none());
}

#[test]
fn dots_lifecycle_metadata_does_not_allow_unknown_or_multiple_payloads() {
    for event in ["itemStarted", "itemCompleted"] {
        for item in [
            json!({}),
            json!({"imageGeneration":{"id":"cloud"}}),
            json!({"commandExecution":{"id":"cloud"}}),
            json!({"webSearch":{"id":"cloud"}}),
            json!({"agentMessage":{"id":"a","text":"x"},"reasoning":{"id":"b"}}),
            json!({"agentMessage":{"id":"a","text":"x"},"unknown":{}}),
        ] {
            assert_eq!(
                parser()
                    .accept(lifecycle(event, item))
                    .unwrap_err()
                    .code
                    .as_deref(),
                Some("dots_item_unsupported")
            );
        }
    }
}

#[test]
fn dots_dynamic_tool_lifecycle_never_creates_a_call_or_allows_undeclared_tools() {
    let mut parser = parser();
    parser
        .aliases
        .insert("gateway_tool_0".into(), "fixture".into());
    for kind in ["itemStarted", "itemCompleted"] {
        let valid = tool_lifecycle(kind, "gateway_tool_0");
        parser.accept(valid.clone()).unwrap();
        assert!(parser.calls.is_empty());
        assert!(parser.updates.is_empty());
        let mut namespaced = valid;
        namespaced["result"]["notification"][kind]["params"]["item"]["dynamicToolCall"]
            ["namespace"] = json!("cloud");
        for invalid in [namespaced, tool_lifecycle(kind, "web_search")] {
            assert_eq!(
                parser.accept(invalid).unwrap_err().code.as_deref(),
                Some("dots_item_unsupported")
            );
        }
    }
}

#[tokio::test]
async fn dots_timestamped_lifecycle_passes_json_and_sse_projections() {
    for responses in [false, true] {
        for stream in [false, true] {
            let req = if responses {
                crate::protocol::responses::normalize_responses(json!({
                    "model":"fixture-model","input":"hello","stream":stream
                }))
                .unwrap()
            } else {
                crate::protocol::openai::normalize_chat_completions(json!({
                    "model":"fixture-model","messages":[{"role":"user","content":"hello"}],"stream":stream
                })).unwrap()
            };
            let server = fixture::Server::start(vec![round()], false).await;
            let runtime = Runtime::default();
            if !stream {
                let answer = run_json(&runtime, &server, &req).await.unwrap();
                if responses {
                    assert_eq!(answer["output"][0]["content"][0]["text"], "DOTS_OK");
                    assert_eq!(answer["status"], "completed");
                } else {
                    assert_eq!(answer["choices"][0]["message"]["content"], "DOTS_OK");
                    assert_eq!(answer["choices"][0]["finish_reason"], "stop");
                }
            } else {
                let response = with_caller(runtime.execute_stream_at(
                    &rquest::Client::builder().no_proxy().build().unwrap(),
                    Duration::from_secs(3),
                    "account-a",
                    &payload(),
                    &req,
                    "fixture-model",
                    &server.url,
                ))
                .await
                .unwrap();
                let UpstreamStreamingResponse::NativeEvents(mut body) =
                    response.split_native_usage().0
                else {
                    panic!("native SSE")
                };
                let mut text = String::new();
                let mut completed = false;
                let mut count = 0;
                while let Some(frame) = tokio::time::timeout(Duration::from_secs(3), body.next())
                    .await
                    .unwrap()
                {
                    count += 1;
                    assert!(count < 64);
                    let frame = frame.unwrap();
                    let wire = std::str::from_utf8(&frame).unwrap();
                    let data = wire
                        .lines()
                        .find_map(|line| line.strip_prefix("data: "))
                        .unwrap();
                    if data == "[DONE]" {
                        continue;
                    }
                    let value: Value = serde_json::from_str(data).unwrap();
                    if responses {
                        if value["type"] == "response.output_text.delta" {
                            text.push_str(value["delta"].as_str().unwrap());
                        }
                        completed |= value["type"] == "response.completed";
                    } else {
                        if let Some(delta) = value
                            .pointer("/choices/0/delta/content")
                            .and_then(Value::as_str)
                        {
                            text.push_str(delta);
                        }
                        completed |=
                            value.pointer("/choices/0/finish_reason") == Some(&json!("stop"));
                    }
                }
                assert_eq!(text, "DOTS_OK");
                assert!(completed);
            }
            assert_eq!(server.methods(), ["Prewarm", "Attach", "AddUserMessage"]);
        }
    }
}
