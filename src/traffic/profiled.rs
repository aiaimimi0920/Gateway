//! wreq normally removes Content-Encoding and Content-Length before returning.
//! Keep its negotiated representation and streaming decoder, placing the tap
//! between the two. No extra HTTP call, drained body or inferred wire length.
use super::{body, Attempt};
use axum::http::{self, header};
use bytes::Bytes;
use http_body::{Body, Frame, SizeHint};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};
use tokio::time::{sleep_until, Instant, Sleep};
use tower::{service_fn, ServiceExt};
use transport_http::decompression::{Decompression, DecompressionBody};

#[cfg(test)]
#[path = "profiled_tests.rs"]
mod tests;

#[derive(Clone, Copy)]
pub(crate) enum Budget {
    Total(Duration),
    Idle(Duration),
    Managed,
}

// Keep the wreq timers on the original HTTP body. When a codec buffers data
// also enforce the same budget at decoded frame boundaries. Receiving bytes
// that produce no output must never keep a stalled stream alive indefinitely.
struct Decoded {
    inner: DecompressionBody<rquest::Body>,
    attempt: Attempt,
    timer: Option<Pin<Box<Sleep>>>,
    idle: Option<Duration>,
}

impl Decoded {
    fn new(
        inner: DecompressionBody<rquest::Body>,
        attempt: Attempt,
        start: Instant,
        budget: Budget,
    ) -> Self {
        let (timer, idle) = match budget {
            Budget::Total(duration) => (Some(Box::pin(sleep_until(start + duration))), None),
            Budget::Idle(duration) => (None, Some(duration)),
            Budget::Managed => (None, None),
        };
        Self {
            inner,
            attempt,
            timer,
            idle,
        }
    }
}

impl Body for Decoded {
    type Data = Bytes;
    type Error = tower::BoxError;

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        if let Some(duration) = self.idle {
            self.timer
                .get_or_insert_with(|| Box::pin(tokio::time::sleep(duration)));
        }
        if self
            .timer
            .as_mut()
            .is_some_and(|t| t.as_mut().poll(cx).is_ready())
        {
            return Poll::Ready(Some(Err(std::io::Error::from(
                std::io::ErrorKind::TimedOut,
            )
            .into())));
        }
        let poll = Pin::new(&mut self.inner).poll_frame(cx);
        if let Poll::Ready(Some(Ok(frame))) = &poll {
            if let Some(bytes) = frame.data_ref() {
                self.attempt
                    .update(|h| h.response_observed_bytes += bytes.len() as u64);
            }
            if let Some(duration) = self.idle {
                if let Some(t) = &mut self.timer {
                    t.as_mut().reset(Instant::now() + duration);
                }
            }
        }
        poll
    }
}

fn submitted(attempt: &Attempt, request: &rquest::Request) {
    let len = request.body().map_or(Some(0), |b| b.size_hint().exact());
    if let Some(len) = len {
        attempt.request(len, len, body::encoding(request.headers()), false, 0);
    } else {
        attempt.incomplete();
    }
}

pub(crate) async fn send(
    builder: rquest::RequestBuilder,
    budget: Budget,
) -> rquest::Result<rquest::Response> {
    let Some(attempt) = Attempt::begin("http") else {
        return builder.send().await;
    };
    // Disable only this invocation's inner decoder. wreq 0.16.1 uses this
    // same tower-http version with all four codings and a Range override.
    // No ambient Accept-Encoding is supplied by our pinned client profiles.
    let (client, request) = builder
        .gzip(false)
        .deflate(false)
        .brotli(false)
        .zstd(false)
        .build_split();
    let mut request = request?;
    submitted(&attempt, &request);
    if request.headers().contains_key(header::RANGE) {
        request.headers_mut().insert(
            header::ACCEPT_ENCODING,
            http::HeaderValue::from_static("identity"),
        );
    }
    let start = Instant::now();
    let service = service_fn(|request: http::Request<rquest::Body>| {
        let original = request.uri().clone();
        let send = client.execute(request.into());
        let attempt = attempt.clone();
        async move {
            let response = send.await?;
            if response.uri() != &original {
                // Redirect intermediates are internal to wreq.
                attempt.incomplete();
            }
            attempt.headers(response.status().as_u16(), response.headers());
            let mut response: http::Response<rquest::Body> = response.into();
            let encoded = response.headers().contains_key(header::CONTENT_ENCODING);
            if encoded {
                response.extensions_mut().insert(budget);
            }
            Ok::<_, rquest::Error>(
                response.map(|inner| body::representation(inner, attempt, encoded)),
            )
        }
    });
    let mut response = Decompression::new(service).oneshot(request.into()).await?;
    // Absent coding means no transform was possible. Keep the existing raw
    // read timer and count both sizes at one point with only one lock.
    let Some(budget) = response.extensions_mut().remove::<Budget>() else {
        return Ok(response.map(DecompressionBody::into_inner).into());
    };
    let budget = if response.headers().contains_key(header::CONTENT_ENCODING) {
        // The pinned decoder left an unsupported encoding opaque.
        Budget::Managed
    } else {
        budget
    };
    Ok(response
        .map(|inner| rquest::Body::wrap(Decoded::new(inner, attempt, start, budget)))
        .into())
}

#[cfg(feature = "cpa-rust-transport")]
pub(crate) fn cpa(request: &mut rquest::Request) -> Option<Attempt> {
    let attempt = Attempt::begin("http")?;
    submitted(&attempt, request);
    let counters = attempt.clone();
    request
        .extensions_mut()
        .insert(gateway_cpa_http_transport::ResponseObserver::new(
            move |encoding, size| {
                counters.update(|h| {
                    if size == 0 {
                        h.response_encoding = encoding.into();
                    }
                    h.response_wire_bytes += size as u64;
                })
            },
        ));
    Some(attempt)
}

#[cfg(feature = "cpa-rust-transport")]
pub(crate) fn cpa_response(
    response: rquest::Response,
    attempt: Option<Attempt>,
) -> rquest::Response {
    let Some(attempt) = attempt else {
        return response;
    };
    attempt.update(|h| {
        h.status = Some(response.status().as_u16());
        if body::sse(response.headers()) {
            h.transport = "sse".into();
        }
    });
    let response: http::Response<rquest::Body> = response.into();
    response.map(|inner| body::decoded(inner, attempt)).into()
}
