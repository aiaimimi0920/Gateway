//! A live Attach without a terminal expires, interrupts, and never becomes a success.
use super::{fixture::Server, *};
use crate::protocol::stream_error::StreamError;
use futures::StreamExt;

#[tokio::test]
async fn dots_total_timeout_is_504_for_buffered_and_native_stream_without_retry() {
    for stream in [false, true] {
        let server = Server::start(vec![vec![]], false).await;
        let runtime = Runtime::default();
        let http = rquest::Client::builder().no_proxy().build().unwrap();
        let mut request = request(false);
        request.stream = stream;
        request.raw_body["stream"] = json!(stream);
        let credential = payload();
        // Open normally, then advance only the receive deadline; no network timing race.
        let error = if stream {
            let response = with_caller(runtime.execute_stream_at(
                &http,
                Duration::from_secs(30),
                "account-a",
                &credential,
                &request,
                "fixture-model",
                &server.url,
            ))
            .await
            .unwrap();
            let UpstreamStreamingResponse::NativeEvents(mut events) =
                response.split_native_usage().0
            else {
                panic!("native stream");
            };
            tokio::time::pause();
            tokio::time::advance(Duration::from_secs(31)).await;
            let error = loop {
                match events.next().await {
                    Some(Err(StreamError::Protocol(error))) => {
                        break error.gateway_error().unwrap().clone();
                    }
                    Some(Ok(frame)) => {
                        let text = std::str::from_utf8(&frame).unwrap();
                        assert!(!text.contains("response.completed"));
                    }
                    other => panic!("expected classified timeout, got {other:?}"),
                }
            };
            assert!(events.next().await.is_none());
            tokio::time::resume();
            error
        } else {
            let mut exchange = with_caller(runtime.open(
                &http,
                Duration::from_secs(30),
                "account-a",
                &credential,
                &request,
                "fixture-model",
                &server.url,
            ))
            .await
            .unwrap();
            tokio::time::pause();
            tokio::time::advance(Duration::from_secs(31)).await;
            let error = match exchange.next().await {
                Err(error) => error,
                Ok(_) => panic!("missing terminal must not succeed"),
            };
            tokio::time::resume();
            drop(exchange);
            error
        };
        assert_eq!(error.code.as_deref(), Some("dots_timeout"));
        assert_eq!(error.kind, crate::error::ErrorKind::Timeout);
        assert_eq!(error.http_status, Some(504));
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
        assert!(runtime.pending.lock().unwrap().is_empty());
        server.wait_for("InterruptTurn").await;
        assert_eq!(
            server.methods(),
            ["Prewarm", "Attach", "AddUserMessage", "InterruptTurn"]
        );
    }
}
