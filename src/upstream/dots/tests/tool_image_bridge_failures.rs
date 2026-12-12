//! Ambiguous bridge side effects consume the head and clean up, never replay.
use super::{
    fixture::Server,
    tool_image_bridge::{followup, picture, runtime},
    *,
};
use crate::protocol::responses::normalize_responses;

#[tokio::test]
async fn dots_tool_image_bridge_invalid_receipts_and_rpc_failures_abort_without_replay() {
    for (method, receipt, code, responded) in [
        ("SteerTurn", json!({}), "dots_tool_image_bridge_turn", false),
        (
            "SteerTurn",
            json!({"turnId":"another"}),
            "dots_tool_image_bridge_turn",
            false,
        ),
        (
            "SteerTurn",
            json!({"turnId":42}),
            "dots_tool_image_bridge_turn",
            false,
        ),
        (
            "SteerTurn",
            json!({"error":{"code":13,"message":"fixture"}}),
            "",
            false,
        ),
        (
            "RespondServerRequest",
            json!({"error":{"code":13,"message":"fixture"}}),
            "",
            true,
        ),
        (
            "SteerTurn",
            json!({"turnId":"turn-fixture","result":{"status":503,"error":{"code":14}}}),
            "",
            false,
        ),
        (
            "RespondServerRequest",
            json!({"result":{"status":429,"error":{"code":8}}}),
            "",
            true,
        ),
    ] {
        let server = Server::start(vec![vec![tool("original")]], false).await;
        server.reply(method, Duration::ZERO, receipt);
        let runtime = runtime(true);
        let head = run_json(&runtime, &server, &request(true)).await.unwrap();
        let body = normalize_responses(followup(&head, vec![picture()], true)).unwrap();
        let error =
            tokio::time::timeout(Duration::from_secs(2), run_json(&runtime, &server, &body))
                .await
                .expect("RPC error must not wait for the receive deadline")
                .unwrap_err();
        if !code.is_empty() {
            assert_eq!(error.code.as_deref(), Some(code));
        }
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
        server.wait_for("InterruptTurn").await;
        let methods = server.methods();
        assert_eq!(methods.iter().filter(|m| *m == "SteerTurn").count(), 1);
        assert_eq!(
            methods
                .iter()
                .filter(|m| *m == "RespondServerRequest")
                .count(),
            usize::from(responded)
        );
        assert_eq!(
            server.seen().last().unwrap().1["request"],
            json!({"threadId":"thread-fixture","turnId":"turn-fixture"})
        );
        assert!(runtime.pending.lock().unwrap().is_empty());
        let error = run_json(&runtime, &server, &body).await.unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_continuation_missing"));
        assert_eq!(server.methods(), methods);
    }
}

#[tokio::test]
async fn dots_tool_image_bridge_timeout_or_cancel_does_not_send_original_result() {
    for cancel in [false, true] {
        let server = Server::start(vec![vec![tool("original")]], false).await;
        server.reply(
            "SteerTurn",
            Duration::from_secs(90),
            json!({"turnId":"turn-fixture"}),
        );
        let runtime = runtime(true);
        // The parked Rpc retains the first request's transport timeout. Keep it
        // longer than the continuation deadline to exercise the outer guard.
        let head = with_caller(runtime.execute_json_at(
            &rquest::Client::builder().no_proxy().build().unwrap(),
            Duration::from_secs(120),
            "account-a",
            &payload(),
            &request(true),
            "fixture-model",
            &server.url,
        ))
        .await
        .unwrap();
        let body = normalize_responses(followup(&head, vec![picture()], true)).unwrap();
        let worker_runtime = runtime.clone();
        let endpoint = server.url.clone();
        let job = tokio::spawn(async move {
            with_caller(worker_runtime.execute_json_at(
                &rquest::Client::builder().no_proxy().build().unwrap(),
                Duration::from_secs(30),
                "account-a",
                &payload(),
                &body,
                "fixture-model",
                &endpoint,
            ))
            .await
        });
        server.wait_for("SteerTurn").await;
        if cancel {
            job.abort();
            assert!(job.await.unwrap_err().is_cancelled());
        } else {
            tokio::time::pause();
            tokio::time::advance(Duration::from_secs(31)).await;
            let error = job.await.unwrap().unwrap_err();
            tokio::time::resume();
            assert_eq!(error.code.as_deref(), Some("dots_timeout"));
            assert_eq!(error.http_status, Some(504));
            assert!(!error.retryable);
            assert!(matches!(
                error.fallback_hint,
                crate::error::FallbackHint::Abort { .. }
            ));
        }
        server.wait_for("InterruptTurn").await;
        assert_eq!(
            server.methods(),
            [
                "Prewarm",
                "Attach",
                "AddUserMessage",
                "Attach",
                "SteerTurn",
                "InterruptTurn"
            ]
        );
        assert!(runtime.pending.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn dots_tool_images_require_explicit_native_thread_and_turn_before_publication() {
    for (enabled, missing, nested) in [
        (false, "threadId", false),
        (true, "threadId", false),
        (false, "turnId", false),
        (true, "turnId", false),
        (false, "turnId", true),
        (true, "turnId", true),
    ] {
        let mut call = tool("original");
        call["result"]["serverRequest"]["itemToolCall"]["params"]
            .as_object_mut()
            .unwrap()
            .remove(missing);
        if nested {
            call["result"]["serverRequest"]["itemToolCall"]["params"]["turn"] =
                json!({"id":"turn-fixture"});
        }
        let server = Server::start(vec![vec![call]], false).await;
        let error = run_json(&runtime(enabled), &server, &request(true))
            .await
            .unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_tool_invalid"));
        server.wait_for("InterruptTurn").await;
        assert!(!server
            .methods()
            .iter()
            .any(|m| m == "SteerTurn" || m == "RespondServerRequest"));
    }
}
