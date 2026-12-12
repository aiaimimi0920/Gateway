use super::*;
use crate::upstream::dots::tests::{
    continued, delta, done, fixture::Server, payload, request, tool, with_caller,
};
use std::sync::Arc;

fn http() -> rquest::Client {
    rquest::Client::builder().no_proxy().build().unwrap()
}

#[tokio::test]
async fn dots_expired_deadline_rejects_ready_records_and_queued_deltas_before_delivery() {
    for queued in [false, true] {
        for buffered in [done(), tool("late"), json!({"result":{"error":{"code":8}}})] {
            let server = Server::start(vec![vec![]], false).await;
            let runtime = Runtime::default();
            let mut exchange = with_caller(runtime.open(
                &http(),
                Duration::from_secs(30),
                "a",
                &payload(),
                &request(true),
                "fixture-model",
                &server.url,
            ))
            .await
            .unwrap();
            exchange.session.as_mut().unwrap().wire =
                Some(super::super::transport::Ndjson::buffered_for_test(&[
                    delta("before"),
                    buffered,
                ]));
            assert!(
                matches!(exchange.next().await.unwrap(), Update::Delta(Delta::Text(text)) if text == "before")
            );
            if queued {
                exchange
                    .session
                    .as_mut()
                    .unwrap()
                    .events
                    .updates
                    .push_back(Delta::Text("queued".into()));
            }
            exchange.deadline = Instant::now();
            let error = match exchange.next().await {
                Err(error) => error,
                Ok(_) => panic!("expired ready event must not become a success or tool"),
            };
            assert_eq!(error.code.as_deref(), Some("dots_timeout"));
            assert_eq!(error.http_status, Some(504));
            assert!(!error.retryable);
            assert!(!exchange.session.as_ref().unwrap().events.complete);
            drop(exchange);
            server.wait_for("InterruptTurn").await;
            assert!(runtime.pending.lock().unwrap().is_empty());
            assert_eq!(
                server.methods(),
                ["Prewarm", "Attach", "AddUserMessage", "InterruptTurn"]
            );
        }
    }
}

#[tokio::test]
async fn dots_cancel_interrupts_known_turn_and_releases_capacity_after_cleanup() {
    let server = Server::start(vec![vec![tool("c")], vec![]], false).await;
    let runtime = Arc::new(Runtime::default());
    let first = with_caller(runtime.execute_at(
        &http(),
        Duration::from_secs(3),
        "a",
        &payload(),
        &request(true),
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    let continuation = continued(&first.tool_calls);
    let worker_runtime = runtime.clone();
    let endpoint = server.url.clone();
    let worker = tokio::spawn(async move {
        with_caller(worker_runtime.execute_at(
            &http(),
            Duration::from_secs(10),
            "a",
            &payload(),
            &continuation,
            "fixture-model",
            &endpoint,
        ))
        .await
    });
    server.wait_for("RespondServerRequest").await;
    worker.abort();
    let _ = worker.await;
    server.wait_for("InterruptTurn").await;
    let _all = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.slots.clone().acquire_many_owned(CAPACITY as u32),
    )
    .await
    .expect("cancellation cleanup released all slots")
    .unwrap();
    assert_eq!(
        server
            .methods()
            .iter()
            .filter(|m| *m == "AddUserMessage")
            .count(),
        1
    );
}

#[tokio::test]
async fn dots_pending_expiry_is_active_not_access_triggered() {
    let server = Server::start(vec![vec![tool("c")]], false).await;
    let runtime = Runtime::default();
    with_caller(runtime.execute_at(
        &http(),
        Duration::from_secs(3),
        "a",
        &payload(),
        &request(true),
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    assert_eq!(runtime.pending.lock().unwrap().len(), 1);
    tokio::time::pause();
    tokio::time::advance(PENDING_TTL + Duration::from_secs(1)).await;
    tokio::task::yield_now().await;
    tokio::time::resume();
    assert!(runtime.pending.lock().unwrap().is_empty());
    server.wait_for("InterruptTurn").await;
    let _all = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.slots.clone().acquire_many_owned(CAPACITY as u32),
    )
    .await
    .expect("expiry cleanup released all slots")
    .unwrap();
}

#[tokio::test]
async fn dots_claim_cancels_old_timer_and_keeps_only_the_completed_head() {
    let server = Server::start(vec![vec![tool("c")], vec![done()]], false).await;
    let runtime = Runtime::default();
    let first = with_caller(runtime.execute_at(
        &http(),
        Duration::from_secs(3),
        "a",
        &payload(),
        &request(true),
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    let timer = runtime
        .pending
        .lock()
        .unwrap()
        .values()
        .next()
        .unwrap()
        ._timer
        .0
        .abort_handle();
    with_caller(runtime.execute_at(
        &http(),
        Duration::from_secs(3),
        "a",
        &payload(),
        &continued(&first.tool_calls),
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    tokio::task::yield_now().await;
    assert!(timer.is_finished());
    assert_eq!(runtime.pending.lock().unwrap().len(), 1);
    assert_eq!(runtime.slots.available_permits(), CAPACITY - 1);
    let slots = runtime.slots.clone();
    drop(runtime);
    assert_eq!(slots.available_permits(), CAPACITY);
    assert!(!server.methods().iter().any(|name| name == "InterruptTurn"));
}

#[tokio::test]
async fn dots_capacity_rejection_happens_before_network() {
    let server = Server::start(vec![], false).await;
    let runtime = Runtime::default();
    let _all = runtime
        .slots
        .clone()
        .acquire_many_owned(CAPACITY as u32)
        .await
        .unwrap();
    let error = with_caller(runtime.execute_at(
        &http(),
        Duration::from_secs(3),
        "a",
        &payload(),
        &request(false),
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap_err();
    assert_eq!(error.http_status, Some(429));
    assert!(server.methods().is_empty());
}
