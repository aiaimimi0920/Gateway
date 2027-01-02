// ---------------------------------------------------------------------------
// http/sse.rs — Convert a TrackedStream into an axum SSE HTTP response
// ---------------------------------------------------------------------------

use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::{
    body::Body,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use bytes::Bytes;
use futures::{Future, StreamExt};
use tokio::time::{Instant, Sleep};

use crate::protocol::canonical::EndpointKind;
use crate::upstream::stream::TrackedStream;

const SSE_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(5);
const SSE_KEEPALIVE_FRAME: &[u8] = b": keepalive\n\n";

/// Convert a [`TrackedStream`] into a streaming HTTP response.
///
/// The upstream byte stream is forwarded verbatim as `text/event-stream`.
/// This is correct because the upstream providers already emit fully-formed
/// SSE frames; we act as a transparent proxy for the byte stream.
pub fn into_sse_response<E>(
    stream: TrackedStream<E>,
    endpoint_kind: EndpointKind,
) -> impl IntoResponse
where
    E: std::error::Error + Send + Sync + 'static,
{
    let stream = wrap_with_keepalive(stream, SSE_KEEPALIVE_INTERVAL);
    // The tracker already failed settlement. An HTTP body error immediately
    // after a delivered Responses failure can discard that last chunk in hyper.
    // End just the HTTP framing cleanly in this case. A truncated source,
    // protocol violation or translated error still interrupts the HTTP body.
    let stream = stream.take_while(move |item| {
        use crate::protocol::stream_error::StreamError;
        let delivered = endpoint_kind == EndpointKind::Responses
            && item.as_ref().err().is_some_and(|e| {
                let err: &dyn std::error::Error = e;
                matches!(err.downcast_ref::<StreamError<rquest::Error>>(),
                Some(StreamError::Protocol(p)) if p.forwarded_responses_failure)
            });
        futures::future::ready(!delivered)
    });
    // 只在 HTTP Body 边界装箱，保留领域错误及其原始 source 链。
    let mapped =
        stream.map(|r| r.map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>));

    let body = Body::from_stream(mapped);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/event-stream")
        .header(header::CACHE_CONTROL, "no-cache")
        .header(header::CONNECTION, "keep-alive")
        .header("X-Accel-Buffering", "no")
        .body(body)
        .expect("valid SSE response builder")
}

fn wrap_with_keepalive<E>(stream: TrackedStream<E>, interval: Duration) -> KeepAliveStream<E> {
    KeepAliveStream::new(stream, interval)
}

struct KeepAliveStream<E> {
    inner: TrackedStream<E>,
    interval: Duration,
    next_ping: Pin<Box<Sleep>>,
    last_activity: Option<Instant>,
    // At most the three final bytes determine an LF/CRLF blank-line boundary.
    // Start between events, so an idle upstream can still receive a heartbeat.
    tail: [u8; 3],
}

impl<E> KeepAliveStream<E> {
    fn new(inner: TrackedStream<E>, interval: Duration) -> Self {
        Self {
            inner,
            interval,
            next_ping: Box::pin(tokio::time::sleep(interval)),
            last_activity: None,
            tail: *b"\n\n\n",
        }
    }

    fn reset_ping(&mut self) {
        self.next_ping
            .as_mut()
            .reset(Instant::now() + self.interval);
    }
}

impl<E> futures::Stream for KeepAliveStream<E> {
    type Item = Result<Bytes, E>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match Pin::new(&mut self.inner).poll_next(cx) {
            Poll::Ready(Some(item)) => {
                if let Some(bytes) = item.as_ref().ok().filter(|bytes| !bytes.is_empty()) {
                    let n = bytes.len().min(self.tail.len());
                    self.tail.copy_within(n.., 0);
                    self.tail[3 - n..].copy_from_slice(&bytes[bytes.len() - n..]);
                    self.last_activity = Some(Instant::now());
                }
                return Poll::Ready(Some(item));
            }
            Poll::Ready(None) => return Poll::Ready(None),
            Poll::Pending => {}
        }

        // A transport chunk may stop in a UTF-8 character, field, or unfinished
        // event. Injecting even a comment there would change the forwarded event.
        if !self.tail.ends_with(b"\n\n") && self.tail != *b"\n\r\n" {
            return Poll::Pending;
        }
        if let Some(last) = self.last_activity.take() {
            // Defer timer maintenance during bursts, not the idle deadline:
            // downstream backpressure may delay this poll by an entire interval.
            let deadline = last + self.interval;
            self.next_ping.as_mut().reset(deadline);
        }
        if self.next_ping.as_mut().poll(cx).is_ready() {
            self.reset_ping();
            return Poll::Ready(Some(Ok(Bytes::from_static(SSE_KEEPALIVE_FRAME))));
        }

        Poll::Pending
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "sse_error_tests.rs"]
mod error_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::canonical::EndpointKind;
    use crate::upstream::stream::TrackedStream;
    use bytes::Bytes;
    use futures::stream;

    fn make_tracked_stream(chunks: Vec<&'static str>) -> TrackedStream {
        let byte_chunks: Vec<Result<Bytes, rquest::Error>> = chunks
            .iter()
            .map(|s| Ok(Bytes::from_static(s.as_bytes())))
            .collect();
        TrackedStream::new(stream::iter(byte_chunks), |_, _| {})
    }

    #[tokio::test]
    async fn into_sse_response_returns_200() {
        let stream = make_tracked_stream(vec!["data: hello\n\n"]);
        let response = into_sse_response(stream, EndpointKind::ChatCompletions).into_response();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn into_sse_response_content_type_is_text_event_stream() {
        let stream = make_tracked_stream(vec![]);
        let response = into_sse_response(stream, EndpointKind::Messages).into_response();
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(
            content_type.contains("text/event-stream"),
            "expected text/event-stream, got: {content_type}"
        );
    }

    #[tokio::test]
    async fn into_sse_response_cache_control_no_cache() {
        let stream = make_tracked_stream(vec![]);
        let response = into_sse_response(stream, EndpointKind::ChatCompletions).into_response();
        let cc = response
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert_eq!(cc, "no-cache");
    }

    #[tokio::test(start_paused = true)]
    async fn keepalive_defers_ping_during_active_chunks_and_fires_after_idle_interval() {
        let (tx, rx) = futures::channel::mpsc::unbounded::<Result<Bytes, rquest::Error>>();
        let tracked = TrackedStream::new(rx, |_, _| {});
        let mut stream = KeepAliveStream::new(tracked, Duration::from_secs(5));

        tokio::time::advance(Duration::from_secs(3)).await;
        tx.unbounded_send(Ok(Bytes::from_static(b"data: active\n\n")))
            .unwrap();
        assert_eq!(
            stream.next().await.unwrap().unwrap(),
            Bytes::from_static(b"data: active\n\n")
        );

        // Only 3s after active chunk (<5s): ping must not fire yet.
        tokio::time::advance(Duration::from_secs(3)).await;
        assert!(futures::poll!(stream.next()).is_pending());
        tx.unbounded_send(Ok(Bytes::new())).unwrap();
        assert!(stream.next().await.unwrap().unwrap().is_empty());

        // After remaining 2s of idle time (total 5s since last chunk): ping fires.
        tokio::time::advance(Duration::from_secs(2)).await;
        let Poll::Ready(Some(Ok(ping))) = futures::poll!(stream.next()) else {
            panic!("keepalive deadline shifted to the first idle poll");
        };
        assert_eq!(ping.as_ref(), SSE_KEEPALIVE_FRAME);
    }

    #[tokio::test(start_paused = true)]
    async fn keepalive_never_splits_a_fragmented_event() {
        let (tx, rx) = futures::channel::mpsc::unbounded::<Result<Bytes, rquest::Error>>();
        let mut stream =
            KeepAliveStream::new(TrackedStream::new(rx, |_, _| {}), SSE_KEEPALIVE_INTERVAL);
        for part in [b"data: \xc3".as_slice(), b"\xa9\r\n", b"\r", b"\n"] {
            tx.unbounded_send(Ok(Bytes::from_static(part))).unwrap();
            assert_eq!(stream.next().await.unwrap().unwrap().as_ref(), part);
            tokio::time::advance(SSE_KEEPALIVE_INTERVAL).await;
            if part != b"\n" {
                assert!(futures::poll!(stream.next()).is_pending());
            }
        }
        let Poll::Ready(Some(Ok(ping))) = futures::poll!(stream.next()) else {
            panic!("missing keepalive after fragmented CRLF boundary");
        };
        assert_eq!(ping.as_ref(), SSE_KEEPALIVE_FRAME);
    }
}
