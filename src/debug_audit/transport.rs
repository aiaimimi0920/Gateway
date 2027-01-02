//! Observe the application body at the same poll as its consumer. Never drain/replay it.
use super::*;
use bytes::Bytes;
use futures::{FutureExt, Stream, StreamExt};
use http_body::{Body as HttpBody, Frame, SizeHint};
use std::{
    pin::Pin,
    task::{Context, Poll},
};

struct End {
    trace: Trace,
    stage: &'static str,
    finished: bool,
}
impl End {
    fn finish(&mut self, reason: &'static str) {
        if !self.finished {
            self.finished = true;
            self.trace.event(
                "end",
                json!({"for":self.stage,"reason":reason}),
                Bytes::new(),
            );
            if reason != "eof" {
                self.trace.issue(reason);
            }
        }
    }
}
impl Drop for End {
    fn drop(&mut self) {
        self.finish("dropped_before_eof");
    }
}
pub(super) struct Tap<B> {
    inner: B,
    end: End,
}
impl<B: HttpBody> Tap<B> {
    pub fn new(inner: B, trace: Trace, stage: &'static str) -> Self {
        let mut end = End {
            trace,
            stage,
            finished: false,
        };
        if inner.is_end_stream() {
            end.finish("eof");
        }
        Self { inner, end }
    }
}
impl<B: HttpBody<Data = Bytes> + Unpin> HttpBody for Tap<B> {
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
        let result = Pin::new(&mut self.inner).poll_frame(cx);
        match &result {
            Poll::Ready(Some(Ok(frame))) => {
                if let Some(bytes) = frame.data_ref() {
                    self.end.trace.data(self.end.stage, bytes.clone());
                }
                if frame.is_trailers() {
                    self.end.trace.issue("trailers_not_recorded");
                }
                if self.inner.is_end_stream() {
                    self.end.finish("eof");
                }
            }
            Poll::Ready(Some(Err(_))) => self.end.finish("transport_error"),
            Poll::Ready(None) => self.end.finish("eof"),
            _ => {}
        }
        result
    }
}
struct PlanBuffer {
    bytes: Vec<u8>,
    limit: usize,
}
impl std::io::Write for PlanBuffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.limit - self.bytes.len()
            || self.bytes.try_reserve(bytes.len()).is_err()
        {
            return Err(std::io::ErrorKind::OutOfMemory.into());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub(crate) fn plan(body: Option<&Value>) {
    let Some(t) = current() else { return };
    let Some(body) = body else {
        return t.issue("plan_unavailable");
    };
    let mut out = PlanBuffer {
        bytes: Vec::new(),
        limit: t.remaining(),
    };
    match serde_json::to_writer(&mut out, body) {
        Ok(()) => t.data("plan", out.bytes.into()),
        Err(e) if e.is_io() => t.exhausted(),
        Err(_) => t.issue("plan_unavailable"),
    }
}
pub(crate) fn profiled(builder: &rquest::RequestBuilder) {
    let Some(t) = current() else { return };
    snapshot(t, builder.try_clone().and_then(|b| b.build().ok()));
}
pub(crate) fn prepared(request: &rquest::Request) {
    if let Some(t) = current() {
        snapshot(t, request.try_clone());
    }
}
fn snapshot(t: Trace, request: Option<rquest::Request>) {
    use http_body_util::BodyExt;
    // wreq only clones reusable Full<Bytes> bodies. Never poll the live request.
    let Some(mut request) = request else {
        t.issue("non_replayable_request");
        return;
    };
    let meta = json!({"method":request.method().as_str(),"headers":t.headers(request.headers()),"target":t.tag(request.uri().to_string().as_bytes())});
    let Some(body) = request.body_mut().take() else {
        t.issue("body_unavailable");
        return;
    };
    if let Some(Ok(data)) = body.collect().now_or_never() {
        t.event("wire", meta, data.to_bytes());
    } else {
        t.issue("non_replayable_request");
    }
}
pub(crate) fn response(response: rquest::Response) -> rquest::Response {
    let Some(t) = current() else { return response };
    t.status("upstream", response.status().as_u16(), response.headers());
    let response: axum::http::Response<rquest::Body> = response.into();
    response
        .map(|body| rquest::Body::wrap(Tap::new(body, t, "upstream")))
        .into()
}
pub(crate) fn native(builder: &reqwest::RequestBuilder) {
    let Some(t) = current() else { return };
    let Some(request) = builder.try_clone().and_then(|b| b.build().ok()) else {
        t.issue("non_replayable_request");
        return;
    };
    if let Some(bytes) = request.body().and_then(|b| b.as_bytes()) {
        if bytes.len() > t.remaining() {
            return t.exhausted();
        }
        t.event("wire",json!({"method":request.method().as_str(),"headers":t.headers(request.headers()),"target":t.tag(request.url().as_str().as_bytes())}),Bytes::copy_from_slice(bytes));
    } else {
        t.issue("body_unavailable");
    }
}
pub(crate) fn native_stream(
    response: reqwest::Response,
) -> impl Stream<Item = Result<Bytes, reqwest::Error>> + Unpin {
    let attempt = response
        .extensions()
        .get::<crate::traffic::Attempt>()
        .cloned();
    let mut end = current().map(|trace| {
        trace.status("upstream", response.status().as_u16(), response.headers());
        if response
            .extensions()
            .get::<crate::http_client::FollowedRedirect>()
            .is_some()
        {
            trace.issue("redirect_hops_unobserved");
        }
        End {
            trace,
            stage: "upstream",
            finished: false,
        }
    });
    let mut stream = response.bytes_stream();
    futures::stream::poll_fn(move |cx| {
        let poll = stream.poll_next_unpin(cx);
        if let (Some(attempt), Poll::Ready(Some(Ok(data)))) = (&attempt, &poll) {
            attempt.response(data.len());
        }
        if let Some(end) = &mut end {
            match &poll {
                Poll::Ready(Some(Ok(data))) => end.trace.data("upstream", data.clone()),
                Poll::Ready(Some(Err(_))) => end.finish("transport_error"),
                Poll::Ready(None) => end.finish("eof"),
                _ => {}
            }
        }
        poll
    })
}
pub(crate) fn ws_frame(stage: &'static str, text: &str) {
    if let Some(t) = current() {
        t.data(stage, Bytes::copy_from_slice(text.as_bytes()));
    }
}
