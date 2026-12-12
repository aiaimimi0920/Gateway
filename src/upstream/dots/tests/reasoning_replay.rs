//! Replayed public summaries must belong to the exact live history, never a fresh thread.
use super::{fixture::Server, *};
use crate::protocol::responses::normalize_responses;
use futures::StreamExt;

pub(super) fn summary(text: &str) -> Value {
    note(
        "itemReasoningSummaryTextDelta",
        json!({
            "threadId":"thread-fixture","turnId":"turn-fixture",
            "itemId":"reasoning-fixture","summaryIndex":0,"delta":text
        }),
    )
}

pub(super) fn body(tools: bool) -> Value {
    let mut body = json!({
        "model":"fixture-model","reasoning":{"summary":"auto"},
        "input":[{"role":"developer","content":"fixture instructions"},{"role":"user","content":"hello"}]
    });
    if tools {
        body["input"].as_array_mut().unwrap().insert(
            1,
            json!({
                "type":"additional_tools","role":"developer","tools":[{
                    "type":"namespace","name":"fixture","tools":[{
                        "type":"function","name":"read_file","parameters":{"type":"object"}
                    }]
                }]
            }),
        );
    }
    body
}

pub(super) fn append(body: &mut Value, response: &Value, tail: Value) {
    let input = body["input"].as_array_mut().unwrap();
    input.extend(response["output"].as_array().unwrap().iter().cloned());
    input.push(tail);
}

pub(super) async fn reply(runtime: &Runtime, server: &Server, body: Value, stream: bool) -> Value {
    let mut request = normalize_responses(body).unwrap();
    if !stream {
        return run_json(runtime, server, &request).await.unwrap();
    }
    request.stream = true;
    request.raw_body["stream"] = json!(true);
    let response = with_caller(runtime.execute_stream_at(
        &rquest::Client::builder().no_proxy().build().unwrap(),
        Duration::from_secs(3),
        "account-a",
        &payload(),
        &request,
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    let crate::upstream::response_types::UpstreamStreamingResponse::NativeEvents(mut events) =
        response.split_native_usage().0
    else {
        panic!("native stream");
    };
    let mut terminal = None;
    while let Some(event) = events.next().await {
        let event = event.unwrap();
        let text = std::str::from_utf8(&event).unwrap();
        let data = text
            .lines()
            .find_map(|line| line.strip_prefix("data: "))
            .unwrap();
        let value: Value = serde_json::from_str(data).unwrap();
        if value["type"] == "response.completed" {
            terminal = Some(value["response"].clone());
        }
    }
    terminal.expect("real terminal")
}

#[tokio::test]
async fn dots_reasoning_full_replay_preserves_multiple_turns_and_json_sse() {
    for stream in [false, true] {
        let server = Server::start(
            vec![
                vec![summary("first summary"), delta("first"), done()],
                vec![summary("second summary"), delta("second"), done()],
                vec![delta("third"), done()],
            ],
            false,
        )
        .await;
        let runtime = Runtime::default();
        let mut body = body(false);
        let first = reply(&runtime, &server, body.clone(), stream).await;
        assert_eq!(first["output"][0]["type"], "reasoning");
        append(&mut body, &first, json!({"role":"user","content":"next"}));
        let request = normalize_responses(body.clone()).unwrap();
        assert_eq!(
            runtime
                .continuation_pin(&request, CALLER)
                .unwrap()
                .unwrap()
                .provider_account_id,
            "account-a"
        );
        assert!(runtime
            .continuation_pin(&request, "another-caller")
            .is_err());
        let second = reply(&runtime, &server, body.clone(), !stream).await;
        append(&mut body, &second, json!({"role":"user","content":"last"}));
        let third = reply(&runtime, &server, body, stream).await;
        assert_eq!(third["output"][0]["content"][0]["text"], "third");
        assert_eq!(
            server
                .methods()
                .iter()
                .filter(|method| *method == "Prewarm")
                .count(),
            1
        );
        assert_eq!(
            server.seen()[6].1["request"]["input"],
            json!({"values":[{"text":{"text":"last"}}]})
        );
    }
}

#[tokio::test]
async fn dots_reasoning_namespace_tool_replay_rejects_tampering_without_consuming_head() {
    let mut final_text = delta("complete");
    final_text["result"]["notification"]["itemAgentMessageDelta"]["params"]["itemId"] =
        json!("final-message");
    let server = Server::start(
        vec![
            vec![summary("public summary"), delta("checking"), tool("read")],
            vec![final_text, done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut body = body(true);
    let first = reply(&runtime, &server, body.clone(), true).await;
    let call = first["output"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["type"] == "function_call")
        .unwrap();
    assert_eq!(call["namespace"], "fixture");
    append(
        &mut body,
        &first,
        json!({"type":"function_call_output","call_id":call["call_id"],"output":"result"}),
    );
    for change in ["text", "id", "order", "duplicate", "missing"] {
        let mut bad = body.clone();
        let items = bad["input"].as_array_mut().unwrap();
        let index = items
            .iter()
            .position(|item| item["type"] == "reasoning")
            .unwrap();
        match change {
            "text" => items[index]["summary"][0]["text"] = json!("changed"),
            "id" => items[index]["id"] = json!("rs_resp_dots_unknown_0"),
            "order" => items.swap(index, index + 1),
            "duplicate" => items.insert(index, items[index].clone()),
            "missing" => {
                items.remove(index);
            }
            _ => unreachable!(),
        }
        let error = run_json(&runtime, &server, &normalize_responses(bad).unwrap())
            .await
            .unwrap_err();
        assert_eq!(
            error.code.as_deref(),
            Some("dots_history_mismatch"),
            "{change}"
        );
        assert_eq!(server.seen().len(), 3);
    }
    let response = reply(&runtime, &server, body, false).await;
    assert_eq!(response["output"][0]["content"][0]["text"], "complete");
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Attach",
            "RespondServerRequest"
        ]
    );
    assert_eq!(server.seen()[4].1["request"]["requestId"], "read");
}

#[tokio::test]
async fn dots_reasoning_unknown_or_expired_receipts_never_start_a_thread() {
    let server = Server::start(
        vec![vec![summary("summary"), delta("first"), done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut body = body(false);
    let first = reply(&runtime, &server, body.clone(), false).await;
    append(&mut body, &first, json!({"role":"user","content":"next"}));
    let request = normalize_responses(body).unwrap();
    assert!(run_json(&Runtime::default(), &server, &request)
        .await
        .is_err());
    runtime
        .pending
        .lock()
        .unwrap()
        .get_mut(first["id"].as_str().unwrap())
        .unwrap()
        .expires = tokio::time::Instant::now();
    assert!(runtime.continuation_pin(&request, CALLER).is_err());
    assert!(run_json(&runtime, &server, &request).await.is_err());
    assert_eq!(server.seen().len(), 3);
}

#[tokio::test]
async fn dots_reasoning_delta_continuation_does_not_require_or_import_receipts() {
    let server = Server::start(
        vec![
            vec![summary("summary only"), done()],
            vec![delta("next"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut body = body(false);
    let first = reply(&runtime, &server, body.clone(), true).await;
    body["previous_response_id"] = first["id"].clone();
    body["input"] = json!([{"role":"developer","content":"fixture instructions"},{"role":"user","content":"next"}]);
    let response = reply(&runtime, &server, body, false).await;
    assert_eq!(response["output"][0]["content"][0]["text"], "next");
    assert_eq!(
        server
            .methods()
            .iter()
            .filter(|method| *method == "Prewarm")
            .count(),
        1
    );
}

#[tokio::test]
async fn dots_reasoning_summary_only_full_replay_works_with_desktop_bridge_disabled() {
    crate::protocol::dots::TEST_DESKTOP_TOOLS
        .scope(false, async {
            let server = Server::start(
                vec![
                    vec![summary("summary only"), done()],
                    vec![delta("next"), done()],
                ],
                false,
            )
            .await;
            let runtime = Runtime::default();
            let mut body = body(false);
            let first = reply(&runtime, &server, body.clone(), false).await;
            append(&mut body, &first, json!({"role":"user","content":"next"}));
            let response = reply(&runtime, &server, body, true).await;
            assert_eq!(response["output"][0]["content"][0]["text"], "next");
            assert_eq!(
                server
                    .methods()
                    .iter()
                    .filter(|method| *method == "Prewarm")
                    .count(),
                1
            );
        })
        .await;
}

#[test]
fn dots_reasoning_output_cache_does_not_apply_input_size_limits() {
    let output = json!({"model":"fixture","output":[{
        "type":"reasoning","id":"rs_resp_dots_fixture_0","status":"completed",
        "summary":[{"type":"summary_text","text":"x".repeat(1024 * 1024 + 1)}]
    }]});
    let mut history = Vec::new();
    assert!(super::super::history::response(&mut history, &output).unwrap());
    assert_eq!(history.len(), 1);
    history.resize(512, [0; 32]);
    assert!(!super::super::history::response(&mut history, &output).unwrap());
    assert_eq!(history.len(), 512);
}

#[tokio::test]
async fn dots_reasoning_cache_limit_keeps_completed_output_and_delta_continuation() {
    let server = Server::start(
        vec![
            vec![delta("first"), done()],
            vec![summary("summary"), delta("second"), done()],
            vec![delta("third"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut body = body(false);
    let first = reply(&runtime, &server, body.clone(), false).await;
    runtime
        .pending
        .lock()
        .unwrap()
        .get_mut(first["id"].as_str().unwrap())
        .unwrap()
        .session
        .history
        .resize(511, [0; 32]);
    body["previous_response_id"] = first["id"].clone();
    let second = reply(&runtime, &server, body.clone(), true).await;
    assert_eq!(second["output"][1]["content"][0]["text"], "second");
    {
        let entries = runtime.pending.lock().unwrap();
        let session = &entries.get(second["id"].as_str().unwrap()).unwrap().session;
        assert!(!session.full_history);
        assert!(session.history.is_empty());
    }
    body["previous_response_id"] = second["id"].clone();
    let third = reply(&runtime, &server, body, false).await;
    assert_eq!(third["output"][0]["content"][0]["text"], "third");
    assert_eq!(
        server
            .methods()
            .iter()
            .filter(|method| *method == "Prewarm")
            .count(),
        1
    );
}
