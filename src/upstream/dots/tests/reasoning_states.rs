//! Public summary receipts are committed only by the owning successful response.
use super::{
    fixture::Server,
    reasoning_replay::{append, body, reply, summary},
    *,
};
use crate::protocol::responses::normalize_responses;
use crate::upstream::dots::state::CAPACITY;
use futures::StreamExt;

#[tokio::test]
async fn dots_reasoning_parallel_heads_cannot_cross_splice_identical_answers() {
    let a = Server::start(
        vec![
            vec![summary("summary A"), delta("same answer"), done()],
            vec![delta("A continued"), done()],
        ],
        false,
    )
    .await;
    let b = Server::start(
        vec![
            vec![summary("summary B"), delta("same answer"), done()],
            vec![delta("B continued"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let first_a = reply(&runtime, &a, body(false), false).await;
    let first_b = reply(&runtime, &b, body(false), true).await;
    let mut full_b = body(false);
    append(
        &mut full_b,
        &first_b,
        json!({"role":"user","content":"next"}),
    );
    let mut crossed = full_b.clone();
    crossed["previous_response_id"] = first_a["id"].clone();
    let error = run_json(&runtime, &a, &normalize_responses(crossed).unwrap())
        .await
        .unwrap_err();
    assert_eq!(error.code.as_deref(), Some("dots_history_mismatch"));
    assert_eq!(a.seen().len(), 3);
    assert_eq!(b.seen().len(), 3);
    assert_eq!(runtime.pending.lock().unwrap().len(), 2);
    assert_eq!(
        runtime
            .continuation_pin(&normalize_responses(full_b.clone()).unwrap(), CALLER)
            .unwrap()
            .unwrap()
            .provider_account_id,
        "account-a"
    );
    let next_b = reply(&runtime, &b, full_b, false).await;
    assert_eq!(next_b["output"][0]["content"][0]["text"], "B continued");
    let mut delta_a = body(false);
    delta_a["previous_response_id"] = first_a["id"].clone();
    delta_a["input"][1]["content"] = json!("next");
    let next_a = reply(&runtime, &a, delta_a, true).await;
    assert_eq!(next_a["output"][0]["content"][0]["text"], "A continued");
    for server in [&a, &b] {
        assert_eq!(
            server.methods().iter().filter(|m| *m == "Prewarm").count(),
            1
        );
    }
}

#[tokio::test]
async fn dots_reasoning_cancelled_summary_never_becomes_a_receipt() {
    let server = Server::start(vec![vec![summary("partial public summary")]], false).await;
    let runtime = Runtime::default();
    let mut raw = body(false);
    raw["stream"] = json!(true);
    let request = normalize_responses(raw.clone()).unwrap();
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
    let id = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let bytes = events.next().await.unwrap().unwrap();
            let frame: Value = serde_json::from_str(
                std::str::from_utf8(&bytes)
                    .unwrap()
                    .lines()
                    .find_map(|line| line.strip_prefix("data: "))
                    .unwrap(),
            )
            .unwrap();
            assert_ne!(frame["type"], "response.completed");
            if frame["type"] == "response.reasoning_summary_text.delta" {
                break frame["item_id"].clone();
            }
        }
    })
    .await
    .unwrap();
    drop(events);
    server.wait_for("InterruptTurn").await;
    assert!(runtime.pending.lock().unwrap().is_empty());
    raw["input"].as_array_mut().unwrap().extend([
        json!({"type":"reasoning","id":id,"status":"completed",
            "summary":[{"type":"summary_text","text":"partial public summary"}]}),
        json!({"role":"user","content":"continue"}),
    ]);
    let request = normalize_responses(raw).unwrap();
    assert!(runtime.continuation_pin(&request, CALLER).is_err());
    assert!(run_json(&runtime, &server, &request).await.is_err());
    assert_eq!(
        server.methods(),
        ["Prewarm", "Attach", "AddUserMessage", "InterruptTurn"]
    );
}

#[tokio::test]
async fn dots_reasoning_tool_resume_deduplicates_old_summary_and_keeps_new_receipt() {
    let old = summary("old summary");
    let mut new = summary("new summary");
    new["result"]["notification"]["itemReasoningSummaryTextDelta"]["params"]["itemId"] =
        json!("new-item");
    let server = Server::start(
        vec![
            vec![old.clone(), tool("read")],
            vec![old, new, delta("finished"), done()],
            vec![delta("next"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut raw = body(true);
    let first = reply(&runtime, &server, raw.clone(), true).await;
    assert_eq!(first["output"][0]["summary"][0]["text"], "old summary");
    let call = first["output"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["type"] == "function_call")
        .unwrap();
    append(
        &mut raw,
        &first,
        json!({"type":"function_call_output","call_id":call["call_id"],"output":"ok"}),
    );
    let second = reply(&runtime, &server, raw.clone(), false).await;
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
    let summaries: Vec<_> = second["output"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["type"] == "reasoning")
        .collect();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0]["summary"][0]["text"], "new summary");
    append(&mut raw, &second, json!({"role":"user","content":"next"}));
    let third = reply(&runtime, &server, raw, true).await;
    assert_eq!(third["output"][0]["content"][0]["text"], "next");
    assert_eq!(
        server.methods().iter().filter(|m| *m == "Prewarm").count(),
        1
    );
}

#[tokio::test]
async fn dots_reasoning_drop_after_item_done_before_terminal_does_not_commit() {
    let server = Server::start(vec![vec![summary("complete summary"), done()]], false).await;
    let runtime = Runtime::default();
    let mut raw = body(false);
    raw["stream"] = json!(true);
    let request = normalize_responses(raw.clone()).unwrap();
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
    let receipt = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let bytes = events.next().await.unwrap().unwrap();
            let frame: Value = serde_json::from_str(
                std::str::from_utf8(&bytes)
                    .unwrap()
                    .lines()
                    .find_map(|line| line.strip_prefix("data: "))
                    .unwrap(),
            )
            .unwrap();
            assert_ne!(frame["type"], "response.completed");
            if frame["type"] == "response.output_item.done" {
                break frame["item"].clone();
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(receipt["summary"][0]["text"], "complete summary");
    drop(events);
    let all = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.slots.clone().acquire_many_owned(CAPACITY as u32),
    )
    .await
    .unwrap()
    .unwrap();
    drop(all);
    assert!(runtime.pending.lock().unwrap().is_empty());
    raw["input"]
        .as_array_mut()
        .unwrap()
        .extend([receipt, json!({"role":"user","content":"next"})]);
    let request = normalize_responses(raw).unwrap();
    assert!(runtime.continuation_pin(&request, CALLER).is_err());
    assert!(run_json(&runtime, &server, &request).await.is_err());
    assert_eq!(server.methods(), ["Prewarm", "Attach", "AddUserMessage"]);
}
