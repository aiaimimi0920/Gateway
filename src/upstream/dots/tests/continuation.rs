use super::{fixture::Server, *};

fn next(previous: Option<&str>, full: bool) -> CanonicalRelayRequest {
    let input = if full {
        json!([
            {"role":"user","content":"hello"},
            {"role":"assistant","content":"first"},
            {"role":"user","content":"next"}
        ])
    } else {
        json!("next")
    };
    let mut body = json!({"model":"fixture-model","input":input});
    if let Some(id) = previous {
        body["previous_response_id"] = json!(id);
    }
    crate::protocol::responses::normalize_responses(body).unwrap()
}

#[tokio::test]
async fn dots_previous_json_id_pins_latest_head_and_sends_only_tail() {
    let server = Server::start(
        vec![vec![delta("first"), done()], vec![delta("second"), done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut initial = request(false);
    initial.requested_model = Some(" public-alias ".into());
    let first = run_json(&runtime, &server, &initial).await.unwrap();
    let first_id = first["id"].as_str().unwrap();
    assert!(first_id.starts_with("resp_dots_"));
    assert_eq!(first["model"], "public-alias");
    assert_eq!(
        first["__gateway_dots_model_declaration"]["value"],
        "fixture-model"
    );
    let continuation = next(Some(first_id), false);
    let pin = runtime
        .continuation_pin(&continuation, CALLER)
        .unwrap()
        .unwrap();
    assert_eq!(pin.provider_account_id, "account-a");
    assert_eq!(pin.model, "fixture-model");
    let second = run_json(&runtime, &server, &continuation).await.unwrap();
    assert_ne!(second["id"], first["id"]);
    assert_eq!(second["output"][0]["content"][0]["text"], "second");
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Resume",
            "Attach",
            "AddUserMessage"
        ]
    );
    let seen = server.seen();
    assert_eq!(
        seen[3].1["request"],
        json!({"threadId":"thread-fixture","wait":true,"sharedAccess":false})
    );
    assert_eq!(
        seen[5].1["request"]["input"],
        json!({"values":[{"text":{"text":"next"}}]})
    );
    assert!(runtime.continuation_pin(&continuation, CALLER).is_err());
    assert_eq!(
        run_json(&runtime, &server, &continuation)
            .await
            .unwrap_err()
            .http_status,
        Some(409)
    );
    assert_eq!(server.seen().len(), 6);
    let entries = runtime.pending.lock().unwrap();
    assert_eq!(entries.len(), 1);
    let entry = entries.get(second["id"].as_str().unwrap()).unwrap();
    assert!(entry.session.events.response.text.is_empty());
    assert!(entry.session.wire.is_none());
}

#[tokio::test]
async fn dots_ordinary_exact_history_prefix_resumes_and_ignores_known_old_turn() {
    let server = Server::start(
        vec![vec![delta("first"), done()], vec![delta("second"), done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    run_json(&runtime, &server, &request(false)).await.unwrap();
    let second = run_json(&runtime, &server, &next(None, true))
        .await
        .unwrap();
    assert_eq!(second["output"][0]["content"][0]["text"], "second");
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Resume",
            "Attach",
            "AddUserMessage"
        ]
    );
    assert_eq!(
        server.seen()[5].1["request"]["input"],
        json!({"values":[{"text":{"text":"next"}}]})
    );
}

#[tokio::test]
async fn dots_unknown_previous_and_conflicting_explicit_history_never_replay() {
    let server = Server::start(vec![vec![delta("first"), done()]], false).await;
    let runtime = Runtime::default();
    let first = run_json(&runtime, &server, &request(false)).await.unwrap();
    let mut conflict = next(Some(first["id"].as_str().unwrap()), true);
    conflict.messages[1].content = vec![crate::protocol::canonical::ContentPart::Text {
        text: "changed history".into(),
    }];
    assert_eq!(
        run_json(&runtime, &server, &conflict)
            .await
            .unwrap_err()
            .code
            .as_deref(),
        Some("dots_history_mismatch")
    );
    assert_eq!(
        run_json(&runtime, &server, &next(Some("resp_dots_unknown"), false))
            .await
            .unwrap_err()
            .http_status,
        Some(409)
    );
    assert_eq!(server.seen().len(), 3);
    assert!(runtime
        .continuation_pin(&next(Some("resp_other"), false), CALLER)
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn dots_unpinned_changed_full_history_can_start_an_independent_thread() {
    let server = Server::start(
        vec![vec![delta("first"), done()], vec![delta("fresh"), done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    run_json(&runtime, &server, &request(false)).await.unwrap();
    let mut changed = next(None, true);
    changed.messages[1].content = vec![crate::protocol::canonical::ContentPart::Text {
        text: "edited".into(),
    }];
    let result = run_json(&runtime, &server, &changed).await.unwrap();
    assert_eq!(result["output"][0]["content"][0]["text"], "fresh");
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
async fn dots_previous_head_claim_is_atomic_and_in_flight_head_is_not_reusable() {
    let server = Server::start(vec![vec![delta("first"), done()], vec![]], false).await;
    let runtime = Runtime::default();
    let first = run_json(&runtime, &server, &request(false)).await.unwrap();
    let continuation = next(Some(first["id"].as_str().unwrap()), false);
    let exchange = with_caller(runtime.open(
        &rquest::Client::builder().no_proxy().build().unwrap(),
        Duration::from_secs(3),
        "account-a",
        &payload(),
        &continuation,
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    assert!(runtime.continuation_pin(&continuation, CALLER).is_err());
    assert_eq!(
        run_json(&runtime, &server, &continuation)
            .await
            .unwrap_err()
            .http_status,
        Some(409)
    );
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Resume",
            "Attach",
            "AddUserMessage"
        ]
    );
    drop(exchange);
    server.wait_for("InterruptTurn").await;
}

#[tokio::test]
async fn dots_single_function_full_history_normalizes_wire_metadata_without_replaying() {
    let server = Server::start(vec![vec![tool("c")], vec![delta("done"), done()]], false).await;
    let runtime = Runtime::default();
    let first = run_json(&runtime, &server, &request(true)).await.unwrap();
    let call = first["output"][0].clone();
    let mut body = request(true).raw_body;
    body["input"] = json!([
        {"role":"user","content":"hello"},
        call,
        {"type":"function_call_output","call_id":first["output"][0]["call_id"],"output":"fixture output"}
    ]);
    let continuation = crate::protocol::responses::normalize_responses(body).unwrap();
    let result = run_json(&runtime, &server, &continuation).await.unwrap();
    assert_eq!(result["output"][0]["content"][0]["text"], "done");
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
    let mut ordinary = continuation;
    ordinary
        .messages
        .extend(next(None, true).messages.into_iter().skip(1));
    assert!(runtime
        .continuation_pin(&ordinary, CALLER)
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn dots_resumed_failure_interrupts_the_known_new_turn_not_the_completed_old_turn() {
    let server = Server::start(
        vec![
            vec![delta("first"), done()],
            vec![note(
                "itemAgentMessageDelta",
                json!({
                    "threadId":"thread-fixture","turnId":"unknown-turn","itemId":"x","delta":"bad"
                }),
            )],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let first = run_json(&runtime, &server, &request(false)).await.unwrap();
    let continuation = next(Some(first["id"].as_str().unwrap()), false);
    let error = run_json(&runtime, &server, &continuation)
        .await
        .unwrap_err();
    assert_eq!(error.code.as_deref(), Some("dots_event_identity"));
    server.wait_for("InterruptTurn").await;
    let seen = server.seen();
    let interrupt = seen
        .iter()
        .find(|(_, body)| body["method"].as_str().unwrap().ends_with("/InterruptTurn"))
        .unwrap();
    assert_eq!(interrupt.1["request"]["turnId"], "turn-fixture-2");
    assert!(runtime.pending.lock().unwrap().is_empty());
    let _all = tokio::time::timeout(
        Duration::from_secs(3),
        runtime
            .slots
            .clone()
            .acquire_many_owned(super::super::state::CAPACITY as u32),
    )
    .await
    .unwrap()
    .unwrap();
}
