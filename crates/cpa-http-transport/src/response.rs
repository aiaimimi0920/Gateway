//! Streaming decompression with one end-to-end deadline and explicit body limits.
use crate::pool::Lease;
use async_compression::tokio::bufread::{BrotliDecoder, GzipDecoder, ZlibDecoder, ZstdDecoder};
use futures::{StreamExt, TryStreamExt};
use http::{Response, Uri};
use http_body_util::BodyExt;
use rquest::ResponseBuilderExt;
use std::{io, pin::Pin, sync::Arc};
use tokio::{
    io::{AsyncRead, BufReader},
    time::Instant,
};
use tokio_util::io::{ReaderStream, StreamReader};
use wreq_proto::body::Incoming;

const LIMIT: usize = 64 * 1024 * 1024;
type Reader = Box<dyn AsyncRead + Unpin + Send>;
type ChunkStream = Pin<Box<dyn futures::Stream<Item = io::Result<bytes::Bytes>> + Send>>;

/// Optional local request extension. Reports a bounded coding name at size zero
/// and then actual entity chunk sizes before decompression. No body or headers.
#[derive(Clone)]
pub struct ResponseObserver(Arc<dyn Fn(&'static str, usize) + Send + Sync>);

impl ResponseObserver {
    pub fn new(f: impl Fn(&'static str, usize) + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }
}

struct State {
    stream: Option<ChunkStream>,
    lease: Option<Lease>,
    deadline: Option<Instant>,
    total: usize,
}

pub(crate) fn adapt(
    response: Response<Incoming>,
    uri: Uri,
    method: http::Method,
    lease: Lease,
    deadline: Option<Instant>,
    observer: Option<ResponseObserver>,
) -> rquest::Response {
    let (mut parts, incoming) = response.into_parts();
    let encodings: Vec<_> = parts
        .headers
        .get_all(http::header::CONTENT_ENCODING)
        .iter()
        // Invalid or unknown components keep the entire representation opaque.
        .flat_map(|v| v.to_str().unwrap_or("unsupported").split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let no_body = method == http::Method::HEAD
        || parts.status.is_informational()
        || matches!(parts.status.as_u16(), 204 | 304)
        || parts
            .headers
            .get(http::header::CONTENT_LENGTH)
            .is_some_and(|v| v == "0");
    // Retain Gateway's decoding contract, rather than Go's auto-added-gzip-only API contract.
    // Bound nesting so untrusted response metadata cannot create an unbounded decoder stack.
    let should_decompress = !no_body
        && !encodings.is_empty()
        && encodings.len() <= 8
        && encodings
            .iter()
            .all(|e| matches!(e.as_str(), "gzip" | "deflate" | "br" | "zstd"));
    let coding = match encodings.first().map(String::as_str) {
        _ if encodings.len() > 1 => "stacked",
        None | Some("identity") => "identity",
        Some("gzip") => "gzip",
        Some("deflate") => "deflate",
        Some("br") => "br",
        Some("zstd") => "zstd",
        _ => "other",
    };
    if let Some(tap) = &observer {
        tap.0(coding, 0);
    }
    let raw = incoming
        .into_data_stream()
        .inspect_ok(move |chunk| {
            if let Some(tap) = &observer {
                tap.0(coding, chunk.len());
            }
        })
        .map_err(|_| io::Error::other("CPA response read failed"));
    let stream: ChunkStream = if should_decompress {
        let mut raw_total = 0usize;
        let raw = raw.and_then(move |chunk| {
            raw_total = raw_total.saturating_add(chunk.len());
            futures::future::ready(if raw_total > LIMIT {
                Err(io::Error::other(crate::BodyLimitExceeded))
            } else {
                Ok(chunk)
            })
        });
        let mut reader: Reader = Box::new(StreamReader::new(raw));
        for encoding in encodings.iter().rev() {
            let input = BufReader::new(reader);
            reader = match encoding.as_str() {
                "gzip" => {
                    let mut decoder = GzipDecoder::new(input);
                    decoder.multiple_members(true);
                    Box::new(decoder)
                }
                "deflate" => Box::new(ZlibDecoder::new(input)),
                "br" => Box::new(BrotliDecoder::new(input)),
                _ => Box::new(ZstdDecoder::new(input)),
            };
        }
        parts.headers.remove(http::header::CONTENT_ENCODING);
        parts.headers.remove(http::header::CONTENT_LENGTH);
        Box::pin(ReaderStream::with_capacity(reader, 32768))
    } else {
        // Absent or "identity" (or opaque passthrough) skips StreamReader + 32 KiB ReaderStream copy.
        Box::pin(raw)
    };
    let state = State {
        stream: Some(stream),
        lease: Some(lease),
        deadline,
        total: 0,
    };
    let stream = futures::stream::unfold(state, |mut state| async move {
        let source = state.stream.as_mut()?;
        let next = async {
            match state.deadline {
                Some(deadline) => tokio::time::timeout_at(deadline, source.next()).await,
                None => Ok(source.next().await),
            }
        };
        let value = match next.await {
            Err(_) => Some(Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "CPA response deadline",
            ))),
            Ok(value) => value,
        };
        let value = value.map(|chunk| {
            chunk.and_then(|chunk| {
                state.total = state.total.saturating_add(chunk.len());
                if state.total > LIMIT {
                    Err(io::Error::other(crate::BodyLimitExceeded))
                } else {
                    Ok(chunk)
                }
            })
        });
        if value.as_ref().is_none_or(|v| v.is_err()) {
            // Release/close before publishing EOF or error; abandoned streams drop State too.
            state.stream.take();
            if value.is_none() {
                if let Some(lease) = state.lease.as_mut() {
                    lease.body_complete = true;
                }
            }
            state.lease.take();
        }
        value.map(|value| (value, state))
    });
    let mut response = Response::builder()
        .status(parts.status)
        .version(parts.version)
        .uri(uri)
        .body(rquest::Body::wrap_stream(stream))
        .expect("validated HTTP response parts");
    *response.headers_mut() = parts.headers;
    response.extensions_mut().extend(parts.extensions);
    response.into()
}
