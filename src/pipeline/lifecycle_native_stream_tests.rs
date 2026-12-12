//! A broken native response after visible output is not an account rejection.
use super::{test_support::*, Owner, Semaphore, Stage};
use crate::pipeline::{request_budget::RequestBudget, stage_send, PipelineOutput};
use crate::protocol::{responses::normalize_responses, stream_error::StreamError};
use axum::{body::Body, routing::post, Router};
use bytes::Bytes;
use futures::{stream, StreamExt};
use serde_json::json;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tokio::sync::oneshot;

#[test]
fn native_body_interruptions_never_replay_or_trip_model_health() {
    run(interrupted);
}

async fn interrupted() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let calls = Arc::new(AtomicUsize::new(0));
    let disconnect = Arc::new(Semaphore::new(0));
    let handler = {
        let calls = calls.clone();
        let disconnect = disconnect.clone();
        move |_: Bytes| {
            calls.fetch_add(1, Ordering::SeqCst);
            let disconnect = disconnect.clone();
            async move {
                let first = stream::once(async {
                    Ok::<_, std::io::Error>(Bytes::from_static(
                        b"data: {\"type\":\"response.created\",\"response\":{\"id\":\"resp_fixture\"}}\n\n",
                    ))
                });
                let tail = stream::once(async move {
                    disconnect.acquire_owned().await.unwrap().forget();
                    Err(std::io::Error::other("fixture disconnected after handoff"))
                });
                (
                    [("content-type", "text/event-stream")],
                    Body::from_stream(first.chain(tail)),
                )
            }
        }
    };
    let app = Router::new().route("/v1/responses", post(handler));
    let (shutdown, done) = oneshot::channel();
    let server = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = done.await;
            })
            .await
            .unwrap()
    });
    let fixture = Fixture::with_quota(
        json!({"providers":[{
            "id":"native-fixture", "base_url":base, "api_key":"fixture-only",
            "supported_models":["synthetic-model"], "request_wait":{"mode":"disabled"}
        }]}),
        "token_prepaid",
        1000,
    )
    .await;
    let state = &fixture.console.state;
    let controller = state.concurrency_registry.get_or_create("native-fixture");
    let before = controller.snapshot().current_limit;
    for attempt in 1..=4 {
        let mut ctx = fixture.ctx();
        ctx.canonical_req = normalize_responses(json!({
            "model":"synthetic-model", "stream":true, "input":"hello"
        }))
        .unwrap();
        ctx.stream = true;
        ctx.request_budget = RequestBudget::for_request(&ctx.canonical_req);
        ctx.candidates = state
            .route_config
            .snapshot()
            .resolve_candidates(Some("synthetic-model"));
        let owner = Owner::begin(ctx, state, Arc::new(Semaphore::new(1)))
            .await
            .unwrap();
        let (mut owner, admitted) = owner.steps(&[Stage::Audit, Stage::Filter]).await.unwrap();
        admitted.unwrap();
        let output = Box::pin(stage_send::run(owner.ctx.as_mut().unwrap(), state)).await;
        let PipelineOutput::Sse(mut response) = owner.finish(output).await.unwrap() else {
            panic!("expected native stream")
        };
        assert!(response
            .next()
            .await
            .unwrap()
            .unwrap()
            .starts_with(b"data: "));
        disconnect.add_permits(1);
        assert!(matches!(
            response.next().await,
            Some(Err(StreamError::NativeTransport(_)))
        ));
        assert!(response.next().await.is_none());
        drop(response);
        assert_eq!(calls.load(Ordering::SeqCst), attempt);
        assert_eq!(controller.snapshot().active_count, 0);
        assert_eq!(controller.snapshot().current_limit, before);
        assert_eq!(
            state
                .lifecycle
                .smart_routing
                .score("native-fixture", "synthetic-model"),
            100.0
        );
        assert_eq!(state.lifecycle.model_circuits.reports(), json!([]));
        assert_eq!(state.lifecycle.request_waiters.retained_slots(), 0);
    }
    shutdown.send(()).unwrap();
    server.await.unwrap();
    loop {
        let rows = fixture
            .local
            .list_audits(&Default::default())
            .await
            .unwrap();
        if rows.len() == 4 && rows.iter().all(|row| row.status != "running") {
            for row in rows {
                assert_eq!(row.status, "failed");
                assert!(row.upstream_status.is_none());
                let trace = row.route_trace.unwrap();
                assert_eq!(trace["routeAttemptCount"], 1);
                assert_eq!(trace["terminationReason"], "upstream_interrupted");
                assert_eq!(trace["fallbackEligible"], false);
                assert!(trace["failureClass"].is_null());
                assert!(trace["failureScope"].is_null());
                let category = trace["networkCategory"].as_str().unwrap();
                assert_eq!(trace["errorCode"], format!("native_transport_{category}"));
                assert!(row.error_summary.unwrap().contains("phase=after_handoff"));
            }
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(fixture.balance().await, (1000, 0));
    let penalties: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM credential_model_states")
        .fetch_one(&fixture.local.pool)
        .await
        .unwrap();
    assert_eq!(penalties, 0);
    fixture.close().await;
}
