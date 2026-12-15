use super::{fixture::Server, *};
use crate::upstream::dots::{
    events::Events,
    history,
    state::{Binding, Session},
    transport::Rpc,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::time::Instant;

async fn parked(runtime: &Runtime, server: &Server, id: &str, complete: bool) {
    with_caller(async {
        let mut events = Events::new(
            "thread-fixture".into(),
            "turn-fixture".into(),
            "fixture-model",
            HashMap::new(),
            &json!({}),
        )
        .unwrap();
        events.complete = complete;
        let session = Session {
            image_replay: Default::default(),
            rpc: Rpc::new(
                &rquest::Client::builder().no_proxy().build().unwrap(),
                Duration::from_secs(3),
                &payload(),
                &server.url,
            )
            .unwrap(),
            wire: None,
            events,
            permit: Some(runtime.acquire().unwrap()),
            history: vec![],
            full_history: true,
            response_id: id.into(),
        };
        runtime.park(
            Binding::new("account-a", &payload(), "fixture-model"),
            "fixture".into(),
            session,
        );
    })
    .await;
}

fn small_runtime() -> Runtime {
    Runtime {
        slots: Arc::new(tokio::sync::Semaphore::new(2)),
        pending: Arc::new(Mutex::new(HashMap::new())),
        tool_image_steer_bridge: false,
    }
}

#[tokio::test]
async fn dots_turn_limit_is_checked_before_network_but_final_turn_tools_can_finish() {
    use crate::upstream::dots::events::MAX_TURNS;
    let server = Server::start(
        vec![vec![done()], vec![tool("last")], vec![done()], vec![done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let first = run_json(&runtime, &server, &request(true)).await.unwrap();
    {
        let mut entries = runtime.pending.lock().unwrap();
        let events = &mut entries
            .get_mut(first["id"].as_str().unwrap())
            .unwrap()
            .session
            .events;
        for number in 1..MAX_TURNS - 1 {
            assert!(events.has_turn_capacity());
            events.begin_turn(format!("seed-{number}"), false).unwrap();
        }
        events.complete = true;
        assert!(events.has_turn_capacity(), "one new turn remains");
    }
    let mut body = request(true).raw_body;
    body["input"] = json!("last user turn");
    body["previous_response_id"] = first["id"].clone();
    let head = run_json(
        &runtime,
        &server,
        &crate::protocol::responses::normalize_responses(body.clone()).unwrap(),
    )
    .await
    .unwrap();
    body["input"] = json!([{
        "type":"function_call_output", "call_id":head["output"][0]["call_id"], "output":"last result"
    }]);
    body["previous_response_id"] = head["id"].clone();
    let done = run_json(
        &runtime,
        &server,
        &crate::protocol::responses::normalize_responses(body.clone()).unwrap(),
    )
    .await
    .unwrap();
    body["input"] = json!("over the limit");
    body["previous_response_id"] = done["id"].clone();
    let request = crate::protocol::responses::normalize_responses(body).unwrap();
    let before = server.methods();
    for _ in 0..2 {
        let error = run_json(&runtime, &server, &request).await.unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_turn_limit"));
        assert_eq!(error.http_status, Some(409));
        assert!(!error.retryable);
        assert_eq!(server.methods(), before);
        assert!(runtime
            .pending
            .lock()
            .unwrap()
            .contains_key(done["id"].as_str().unwrap()));
    }
    // A separate user-requested conversation remains available, without automatic replay.
    run_json(&runtime, &server, &super::request(false))
        .await
        .unwrap();
    assert_eq!(
        server
            .methods()
            .iter()
            .filter(|method| *method == "Prewarm")
            .count(),
        2
    );
}

#[tokio::test]
async fn dots_capacity_released_before_slow_path_preserves_the_ready_head() {
    let server = Server::start(vec![], false).await;
    let runtime = small_runtime();
    parked(&runtime, &server, "resp_dots_ready", true).await;
    let active = runtime.slots.clone().try_acquire_owned().unwrap();
    assert!(runtime.slots.clone().try_acquire_owned().is_err());
    // Deterministic interleaving: the fast attempt failed, then another turn ended.
    drop(active);
    let permit = runtime.acquire_after_contention().unwrap();
    assert!(runtime
        .pending
        .lock()
        .unwrap()
        .contains_key("resp_dots_ready"));
    assert_eq!(runtime.slots.available_permits(), 0);
    assert!(server.methods().is_empty());
    drop(permit);
    assert_eq!(runtime.slots.available_permits(), 1);
}

#[tokio::test]
async fn dots_capacity_evicts_only_completed_heads_not_pending_tools() {
    let server = Server::start(vec![], false).await;
    let runtime = small_runtime();
    parked(&runtime, &server, "resp_dots_ready", true).await;
    parked(&runtime, &server, "resp_dots_pending", false).await;
    let permit = runtime.acquire().unwrap();
    {
        let entries = runtime.pending.lock().unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries.contains_key("resp_dots_pending"));
    }
    assert_eq!(runtime.acquire().unwrap_err().http_status, Some(429));
    assert!(server.methods().is_empty());
    drop(permit);
    drop(runtime);
    server.wait_for("InterruptTurn").await;
}

#[tokio::test]
async fn dots_completed_cache_expires_actively_without_interrupting_a_finished_turn() {
    let server = Server::start(vec![vec![delta("first"), done()]], false).await;
    let runtime = Runtime::default();
    let result = run_json(&runtime, &server, &request(false)).await.unwrap();
    let continuation = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","input":"next","previous_response_id":result["id"]
    }))
    .unwrap();
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(601)).await;
    tokio::task::yield_now().await;
    tokio::time::resume();
    assert!(runtime.pending.lock().unwrap().is_empty());
    assert!(runtime.continuation_pin(&continuation, CALLER).is_err());
    assert_eq!(
        runtime.slots.available_permits(),
        super::super::state::CAPACITY
    );
    assert_eq!(server.methods(), ["Prewarm", "Attach", "AddUserMessage"]);
}

#[tokio::test]
async fn dots_expired_previous_fails_before_network_even_before_timer_runs() {
    let server = Server::start(vec![vec![delta("first"), done()]], false).await;
    let runtime = Runtime::default();
    let result = run_json(&runtime, &server, &request(false)).await.unwrap();
    runtime
        .pending
        .lock()
        .unwrap()
        .values_mut()
        .next()
        .unwrap()
        .expires = Instant::now() - Duration::from_secs(1);
    let continuation = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","input":"next","previous_response_id":result["id"]
    }))
    .unwrap();
    assert!(runtime.continuation_pin(&continuation, CALLER).is_err());
    assert_eq!(
        run_json(&runtime, &server, &continuation)
            .await
            .unwrap_err()
            .http_status,
        Some(409)
    );
    assert_eq!(server.methods(), ["Prewarm", "Attach", "AddUserMessage"]);
}

#[tokio::test]
async fn dots_agent_handoff_does_not_claim_completed_parent_with_matching_prefix() {
    let server = Server::start(
        vec![
            vec![delta("parent answer"), done()],
            vec![delta("child answer"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let parent = run_json(&runtime, &server, &request(false)).await.unwrap();
    let child = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","input":[
            {"role":"user","content":"hello"},
            {"role":"assistant","content":"parent answer"},
            {"type":"agent_message","id":"amsg_00000000-0000-4000-8000-000000000002",
             "author":"/root","recipient":"/root/paris","content":[
                 {"type":"input_text","text":"Message Type: NEW_TASK\nTask name: /root/paris\nSender: /root\nPayload:\n"},
                 {"type":"encrypted_content","encrypted_content":"Only answer Paris."}
             ]}
        ]
    })).unwrap();
    let result = run_json(&runtime, &server, &child).await.unwrap();
    assert_eq!(result["output"][0]["content"][0]["text"], "child answer");
    assert!(runtime
        .pending
        .lock()
        .unwrap()
        .contains_key(parent["id"].as_str().unwrap()));
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Prewarm",
            "Attach",
            "AddUserMessage"
        ]
    );
}

#[tokio::test]
async fn dots_agent_handoff_with_inherited_reasoning_receipts_starts_child_and_continues_cleanly() {
    use super::reasoning_replay::{body, summary};
    let server = Server::start(
        vec![
            vec![summary("parent thought"), delta("parent answer"), done()],
            vec![summary("child thought"), tool("c_child")],
            vec![delta("child final"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let parent_req = crate::protocol::responses::normalize_responses(body(false)).unwrap();
    let parent = run_json(&runtime, &server, &parent_req).await.unwrap();
    let parent_receipt = parent["output"][0].clone();
    assert_eq!(parent_receipt["type"], "reasoning");

    let handoff = json!({
        "type":"agent_message","id":"amsg_00000000-0000-4000-8000-000000000099",
        "author":"/root","recipient":"/root/worker","content":[
            {"type":"input_text","text":"Message Type: NEW_TASK\nTask name: /root/worker\nSender: /root\nPayload:\n"},
            {"type":"encrypted_content","encrypted_content":"Run child tool."}
        ]
    });
    let child_turn_1 = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","reasoning":{"summary":"auto"},
        "tools":[{"type":"function","name":"read","parameters":{"type":"object"}}],
        "input":[
            {"role":"developer","content":"fixture instructions"},
            {"role":"user","content":"hello"},
            parent_receipt.clone(),
            {"role":"assistant","content":"parent answer"},
            handoff.clone()
        ]
    }))
    .unwrap();
    assert_eq!(
        runtime.continuation_pin(&child_turn_1, CALLER).unwrap(),
        None
    );
    let child_1 = run_json(&runtime, &server, &child_turn_1).await.unwrap();
    let child_receipt = child_1["output"][0].clone();
    let child_call = child_1["output"][1].clone();
    assert_eq!(child_receipt["type"], "reasoning");
    assert_eq!(child_call["type"], "function_call");

    let child_turn_2 = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","reasoning":{"summary":"auto"},
        "tools":[{"type":"function","name":"read","parameters":{"type":"object"}}],
        "input":[
            {"role":"developer","content":"fixture instructions"},
            {"role":"user","content":"hello"},
            parent_receipt,
            {"role":"assistant","content":"parent answer"},
            handoff,
            child_receipt,
            child_call.clone(),
            {"type":"function_call_output","call_id":child_call["call_id"],"output":"ok"}
        ]
    }))
    .unwrap();
    assert!(runtime
        .continuation_pin(&child_turn_2, CALLER)
        .unwrap()
        .is_some());
    let child_2 = run_json(&runtime, &server, &child_turn_2).await.unwrap();
    assert_eq!(child_2["output"][0]["content"][0]["text"], "child final");
}

#[test]
fn dots_history_fingerprints_normalize_only_function_wire_copies() {
    let mut chat = json!({"role":"assistant","content":[],"tool_calls":[{
        "id":"call_dots_test","type":"function","name":"read","arguments":"{}","raw":{}
    }]});
    let original = chat.clone();
    let mut responses = chat.clone();
    responses["tool_calls"][0]["type"] = json!("function_call");
    responses["tool_calls"][0]["raw"] = json!({"id":"fc_wire","status":"completed"});
    let expected = history::fingerprint(&[chat.clone()]).unwrap();
    assert_eq!(expected, history::fingerprint(&[responses]).unwrap());
    assert_eq!(chat, original);
    chat["tool_calls"][0]["arguments"] = json!("{\"path\":\"different\"}");
    assert_ne!(expected, history::fingerprint(&[chat.clone()]).unwrap());
    chat["tool_calls"][0]["arguments"] = json!("{}");
    chat["tool_calls"][0]["id"] = json!("call_dots_other");
    assert_ne!(expected, history::fingerprint(&[chat]).unwrap());
    assert!(history::fingerprint(&vec![json!({}); 513]).is_err());
}

#[tokio::test]
async fn dots_parked_response_releases_its_text_and_tool_allocations() {
    let text = "x".repeat(256 * 1024);
    for tools in [false, true] {
        let terminal = if tools { tool("c") } else { done() };
        let server = Server::start(vec![vec![delta(&text), terminal]], false).await;
        let runtime = Runtime::default();
        let result = run_json(&runtime, &server, &request(tools)).await.unwrap();
        assert_eq!(
            result["output"][0]["content"][0]["text"].as_str(),
            Some(text.as_str())
        );
        {
            let entries = runtime.pending.lock().unwrap();
            let entry = entries.values().next().unwrap();
            assert!(entry.session.events.response.text.is_empty());
            assert_eq!(entry.session.events.response.text.capacity(), 0);
            assert_eq!(entry.session.events.response.tool_calls.capacity(), 0);
            assert_eq!(entry.session.events.updates.capacity(), 0);
        }
        drop(runtime);
        if tools {
            server.wait_for("InterruptTurn").await;
        }
    }
}
