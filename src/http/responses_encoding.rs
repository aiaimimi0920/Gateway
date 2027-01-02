//! Decode only Responses POST bodies, before the existing JSON/auth/policy path.
//! Never trust a frame size or the HTTP Content-Length as the decoded length.
use crate::{
    error::GatewayError,
    protocol::codex_wire::{HTTP_WINDOW_LOG, MAX_EXPANSION, MAX_ZSTD_BODY},
    state::AppState,
};
use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, Method},
    middleware::Next,
    response::Response,
};
use std::{
    io::{Cursor, Read},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{sync::Semaphore, time::timeout};

const MIB: usize = 1024 * 1024;
static WIRE_MIB: Semaphore = Semaphore::const_new(512);
static DECODERS: Semaphore = Semaphore::const_new(4);

pub(super) fn limit(state: &AppState) -> usize {
    state
        .config
        .max_body_responses_bytes
        .min(state.config.max_request_body_bytes)
        .min(MAX_ZSTD_BODY)
}

fn reject(status: u16, code: &'static str, message: &'static str) -> GatewayError {
    let mut error = GatewayError::bad_request(message).with_code(code);
    error.http_status = Some(status);
    error
}

fn oversized() -> GatewayError {
    reject(
        413,
        "request_too_large",
        "Responses body exceeds size or expansion limit",
    )
}

fn invalid() -> GatewayError {
    GatewayError::bad_request("Invalid or incomplete zstd request")
}

fn unsupported() -> GatewayError {
    reject(
        415,
        "unsupported_content_encoding",
        "Expected one zstd-encoded application/json body",
    )
}

fn busy() -> GatewayError {
    GatewayError::service_unavailable("Request decoder busy")
}

fn check(headers: &HeaderMap) -> Result<bool, GatewayError> {
    let mut values = headers.get_all(header::CONTENT_ENCODING).iter();
    let Some(value) = values.next() else {
        return Ok(false);
    };
    if values.next().is_some() {
        return Err(unsupported());
    }
    let encoding = value.to_str().map_err(|_| unsupported())?.trim();
    if encoding.eq_ignore_ascii_case("identity") {
        return Ok(false);
    }
    if !encoding.eq_ignore_ascii_case("zstd")
        || headers.get_all(header::CONTENT_TYPE).iter().count() != 1
        || !headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
    {
        return Err(unsupported());
    }
    Ok(true)
}

fn declared(headers: &HeaderMap, max: usize) -> Result<Option<usize>, GatewayError> {
    let mut lengths = headers.get_all(header::CONTENT_LENGTH).iter();
    let Some(len) = lengths.next() else {
        return Ok(None);
    };
    if lengths.next().is_some()
        || headers.contains_key(header::TRANSFER_ENCODING)
        || !len.as_bytes().iter().all(u8::is_ascii_digit)
    {
        return Err(invalid());
    }
    let len = len
        .to_str()
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .ok_or_else(invalid)?;
    if len > max {
        return Err(oversized());
    }
    Ok(Some(len))
}

pub(super) async fn decode(
    State(max): State<usize>,
    request: Request,
    next: Next,
) -> Result<Response, GatewayError> {
    if request.method() != Method::POST || !check(request.headers())? {
        return Ok(next.run(request).await);
    }
    let (mut parts, body) = request.into_parts();
    // A rejected/truncated entity never became an application JSON document.
    if let Some(meter) = crate::traffic::current() {
        meter.decoded(0);
    }
    let expected = declared(&parts.headers, max)?;
    // Unknown (e.g. chunked) bodies reserve the full possible wire size.
    // Bound the bytes waiting for workers independently of decoder concurrency.
    let weight = expected.unwrap_or(max).div_ceil(MIB).max(1) as u32;
    let memory = WIRE_MIB.try_acquire_many(weight).map_err(|_| busy())?;
    let wire = timeout(
        Duration::from_secs(120),
        axum::body::to_bytes(body, expected.unwrap_or(max)),
    )
    .await
    .map_err(|_| reject(408, "request_timeout", "Compressed request read timed out"))?
    .map_err(|error| {
        let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(&error);
        while let Some(current) = cause {
            if current.is::<http_body_util::LengthLimitError>() {
                return if expected.is_some_and(|n| n < max) {
                    invalid()
                } else {
                    oversized()
                };
            }
            cause = current.source();
        }
        invalid()
    })?;
    if expected.is_some_and(|n| n != wire.len()) {
        return Err(invalid());
    }
    let slot = timeout(Duration::from_secs(5), DECODERS.acquire())
        .await
        .map_err(|_| busy())?
        .map_err(|_| busy())?;
    let cancel = Cancel(Arc::new(AtomicBool::new(false)));
    let flag = cancel.0.clone();
    let job = tokio::task::spawn_blocking(move || {
        let _guards = (memory, slot);
        inflate(&wire, max, &flag)
    });
    let decoded = timeout(Duration::from_secs(15), job)
        .await
        .map_err(|_| busy())?
        .map_err(|_| busy())??;
    drop(cancel);
    if let Some(meter) = crate::traffic::current() {
        meter.decoded(decoded.len());
    }
    parts.headers.remove(header::CONTENT_ENCODING);
    parts.headers.remove(header::TRANSFER_ENCODING);
    parts
        .headers
        .insert(header::CONTENT_LENGTH, HeaderValue::from(decoded.len()));
    Ok(next
        .run(Request::from_parts(parts, Body::from(decoded)))
        .await)
}

struct Cancel(Arc<AtomicBool>);
impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn inflate(input: &[u8], max: usize, cancel: &AtomicBool) -> Result<Vec<u8>, GatewayError> {
    if input.len() > max {
        return Err(oversized());
    }
    let limit = max.min(input.len().saturating_mul(MAX_EXPANSION));
    let mut decoder = zstd::stream::read::Decoder::with_buffer(Cursor::new(input))
        .map_err(|_| invalid())?
        .single_frame();
    decoder
        .window_log_max(HTTP_WINDOW_LOG)
        .map_err(|_| invalid())?;
    let mut decoded = Vec::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(busy());
        }
        let n = decoder.read(&mut buf).map_err(|_| invalid())?;
        if n == 0 {
            break;
        }
        if n > limit.saturating_sub(decoded.len()) {
            return Err(oversized());
        }
        decoded.try_reserve(n).map_err(|_| busy())?;
        decoded.extend_from_slice(&buf[..n]);
    }
    // A buffered reader could hide junk following the first frame. Cursor
    // exposes exactly how much the decoder consumed from this entity.
    if decoded.is_empty() || decoder.finish().position() != input.len() as u64 {
        return Err(invalid());
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses_zstd_checks_expansion_eof_trailing_bytes_and_cancel() {
        let raw = br#"{ "opaque": [1,"example",false] }"#.repeat(32);
        let mut wire = zstd::bulk::compress(&raw, 1).unwrap();
        let active = AtomicBool::new(false);
        assert_eq!(inflate(&wire, raw.len(), &active).unwrap(), raw);
        let status = |r: Result<Vec<u8>, GatewayError>| r.unwrap_err().public_status().as_u16();
        assert_eq!(status(inflate(&wire, raw.len() - 1, &active)), 413);
        assert_eq!(
            status(inflate(&wire[..wire.len() - 1], raw.len(), &active)),
            400
        );
        assert_eq!(
            status(inflate(&wire, raw.len(), &AtomicBool::new(true))),
            503
        );
        wire.extend_from_within(..);
        assert_eq!(status(inflate(&wire, raw.len(), &active)), 400);
        let bomb = zstd::bulk::compress(&vec![0u8; MIB], 1).unwrap();
        assert_eq!(status(inflate(&bomb, MIB, &active)), 413);
    }
}
