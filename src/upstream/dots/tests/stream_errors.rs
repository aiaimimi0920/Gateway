//! A nested RPC failure is not an empty heartbeat, EOF or a successful terminal.
use super::{fixture::Server, *};
use crate::{error::FallbackHint, protocol::stream_error::StreamError};
use futures::StreamExt;

#[tokio::test]
async fn dots_nested_stream_rpc_errors_preserve_status_without_completion_or_replay() {
    for (result, status) in [
        (
            json!({"error":{"code":"RESOURCE_EXHAUSTED","message":"fixture quota"}}),
            429,
        ),
        (
            json!({"httpStatus":503,"error":{"code":"UNKNOWN","message":"fixture busy"}}),
            503,
        ),
        (json!({"code":8,"error":{"message":"fixture quota"}}), 429),
        (json!({"code":8,"message":"fixture quota"}), 429),
        (json!({"code":"UNAVAILABLE","error":null}), 503),
    ]
    .into_iter()
    .flat_map(|(result, status)| [(json!({"result":result}), status), (result, status)])
    {
        for streaming in [false, true] {
            // Keep the Attach open: ignored error envelopes would incorrectly wait for timeout.
            let server = Server::start(vec![vec![delta("partial"), result.clone()]], false).await;
            let runtime = Runtime::default();
            let error = if streaming {
                let mut request = request(false);
                request.stream = true;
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
                let crate::upstream::response_types::UpstreamStreamingResponse::NativeEvents(
                    mut events,
                ) = response.split_native_usage().0
                else {
                    panic!("native events")
                };
                let mut failure = None;
                let mut text = String::new();
                while let Some(frame) = events.next().await {
                    match frame {
                        Ok(bytes) => text.push_str(std::str::from_utf8(&bytes).unwrap()),
                        Err(StreamError::Protocol(error)) => {
                            assert_eq!(
                                error.to_string(),
                                "upstream stream failed: dots_stream_failed"
                            );
                            failure = Some(error.gateway_error().unwrap().clone());
                        }
                        Err(_) => panic!("expected classified RPC failure"),
                    }
                }
                assert!(text.contains("partial"));
                assert!(!text.contains("response.completed") && !text.contains("[DONE]"));
                failure.expect("nested error cannot be ignored")
            } else {
                run_json(&runtime, &server, &request(false))
                    .await
                    .unwrap_err()
            };
            assert_eq!(error.http_status, Some(status));
            assert!(!error.retryable);
            assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
            assert!(runtime.pending.lock().unwrap().is_empty());
            server.wait_for("InterruptTurn").await;
            assert_eq!(
                server.methods(),
                ["Prewarm", "Attach", "AddUserMessage", "InterruptTurn"]
            );
        }
    }
}

#[tokio::test]
async fn dots_nested_null_error_remains_a_heartbeat() {
    let server = Server::start(
        vec![vec![
            json!({"error":null,"code":0,"result":{"error":null,"code":"OK"}}),
            delta("ok"),
            done(),
        ]],
        false,
    )
    .await;
    let value = run_json(&Runtime::default(), &server, &request(false))
        .await
        .unwrap();
    assert_eq!(value["output"][0]["content"][0]["text"], "ok");
}
