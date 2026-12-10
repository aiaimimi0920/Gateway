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
    }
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
