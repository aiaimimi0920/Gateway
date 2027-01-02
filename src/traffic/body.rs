//! Pass-through taps preserve length hints, errors, trailers and backpressure.
use super::{Attempt, Meter};
use crate::state::AppState;
use axum::{
    body::{Body, Bytes, HttpBody},
    extract::{Request, State},
    http::{header, HeaderMap, Method},
    middleware::Next,
    response::Response,
};
use http_body::{Frame, SizeHint};
use std::{
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

enum Direction {
    Entry(Meter),
    Exit(Meter),
    Plain(Attempt),
    Representation(Attempt),
    #[cfg(feature = "cpa-rust-transport")]
    Decoded(Attempt),
}

struct Counted<B> {
    inner: B,
    direction: Direction,
}

impl<B: HttpBody<Data = Bytes> + Unpin> HttpBody for Counted<B> {
    type Data = Bytes;
    type Error = B::Error;

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, B::Error>>> {
        let poll = Pin::new(&mut self.inner).poll_frame(cx);
        if let Poll::Ready(Some(Ok(frame))) = &poll {
            if let Some(data) = frame.data_ref() {
                match &self.direction {
                    Direction::Entry(m) => m.received(data.len()),
                    Direction::Exit(m) => m.delivered(data.len()),
                    Direction::Plain(a) => a.response(data.len()),
                    Direction::Representation(a) => {
                        a.update(|h| h.response_wire_bytes += data.len() as u64)
                    }
                    #[cfg(feature = "cpa-rust-transport")]
                    Direction::Decoded(a) => {
                        a.update(|h| h.response_observed_bytes += data.len() as u64)
                    }
                }
            }
        }
        if let Direction::Exit(m) = &self.direction {
            match &poll {
                Poll::Ready(Some(Err(_))) => m.finish("interrupted"),
                Poll::Ready(None) => m.finish("completed"),
                Poll::Ready(Some(Ok(_))) if self.inner.is_end_stream() => m.finish("completed"),
                _ => {}
            }
        }
        poll
    }
}

pub(super) fn sse(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("text/event-stream"))
}

pub(crate) async fn observe(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    // GET upgrades are accounted per response.create. Never charge the handshake
    // or an internal management request to a model.
    if request.method() != Method::POST {
        return next.run(request).await;
    }
    let meter = Meter::new(&state, "http");
    meter.0.report.lock().compact = request.uri().path().ends_with("/responses/compact");
    let request = request.map(|inner| {
        Body::new(Counted {
            inner,
            direction: Direction::Entry(meter.clone()),
        })
    });
    let response = meter.scope(next.run(request)).await;
    {
        let mut r = meter.0.report.lock();
        r.client_status = Some(response.status().as_u16());
        if response.status().is_client_error() || response.status().is_server_error() {
            r.termination = "failed".into();
        }
        if sse(response.headers()) {
            r.transport = "sse".into();
        }
    }
    if response.body().is_end_stream() {
        meter.finish("completed");
        return response;
    }
    response.map(|inner| {
        Body::new(Counted {
            inner,
            direction: Direction::Exit(meter),
        })
    })
}

pub(crate) fn encoding(headers: &HeaderMap) -> &'static str {
    let mut values = headers.get_all(header::CONTENT_ENCODING).iter();
    let Some(value) = values.next() else {
        return "identity";
    };
    if values.next().is_some() || value.as_bytes().contains(&b',') {
        return "stacked";
    }
    let value = value.as_bytes().trim_ascii();
    ["identity", "gzip", "zstd", "br", "deflate"]
        .into_iter()
        .find(|name| value.eq_ignore_ascii_case(name.as_bytes()))
        .unwrap_or("other")
}

#[test]
fn coding_labels_are_bounded_and_case_insensitive() {
    let mut headers = HeaderMap::new();
    assert_eq!(encoding(&headers), "identity");
    for (wire, expected) in [
        ("Identity", "identity"),
        ("ZsTd", "zstd"),
        ("Br", "br"),
        ("GZIP, gzip", "stacked"),
        ("private", "other"),
    ] {
        headers.insert(header::CONTENT_ENCODING, wire.parse().unwrap());
        assert_eq!(encoding(&headers), expected);
    }
    headers.append(header::CONTENT_ENCODING, "zstd".parse().unwrap());
    assert_eq!(encoding(&headers), "stacked");
}

impl Attempt {
    pub(crate) fn headers(&self, status: u16, headers: &HeaderMap) {
        self.status(status, encoding(headers), sse(headers));
    }
}

pub(super) fn representation(inner: rquest::Body, attempt: Attempt, encoded: bool) -> rquest::Body {
    rquest::Body::wrap(Counted {
        inner,
        direction: if encoded {
            Direction::Representation(attempt)
        } else {
            Direction::Plain(attempt)
        },
    })
}

#[cfg(feature = "cpa-rust-transport")]
pub(super) fn decoded(inner: rquest::Body, attempt: Attempt) -> rquest::Body {
    rquest::Body::wrap(Counted {
        inner,
        direction: Direction::Decoded(attempt),
    })
}
