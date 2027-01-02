//! Compress the final POST entity once, after all business-level rewrites.
//! CPU saturation, codec failure and poor compression keep the original bytes
//! *before* dispatch. No response ever triggers a second, uncompressed POST.
use super::transport_policy::{self, ZSTD};
use crate::{
    error::GatewayError,
    protocol::codex_wire::{HTTP_WINDOW_LOG, MAX_EXPANSION, MAX_ZSTD_BODY},
    traffic::native::Entity,
};
use reqwest::{header, Method, RequestBuilder};
use std::{io::Write, time::Instant};
use tokio::sync::Semaphore;

const THRESHOLD: usize = 16 * 1024;
static ENCODERS: Semaphore = Semaphore::const_new(4);

fn threshold() -> usize {
    std::env::var("GATEWAY_RESPONSES_ZSTD_MIN_BYTES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(THRESHOLD)
        .clamp(1024, MAX_ZSTD_BODY)
}

fn compress(raw: &[u8], cancelled: impl Fn() -> bool) -> Option<Vec<u8>> {
    let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), 1).ok()?;
    encoder.window_log(HTTP_WINDOW_LOG).ok()?;
    encoder.set_pledged_src_size(Some(raw.len() as u64)).ok()?;
    for chunk in raw.chunks(64 * 1024) {
        if cancelled() || encoder.get_ref().len() >= raw.len() {
            return None;
        }
        encoder.write_all(chunk).ok()?;
    }
    let wire = encoder.finish().ok()?;
    (wire.len() < raw.len() && wire.len().saturating_mul(MAX_EXPANSION) >= raw.len())
        .then_some(wire)
}

pub(super) async fn encode(
    builder: RequestBuilder,
    entity: &mut Entity,
    provider: Option<crate::protocol::call_flow::ResponsesTarget>,
) -> Result<RequestBuilder, GatewayError> {
    if provider.is_none() && std::env::var_os(ZSTD).is_none() {
        return Ok(builder);
    }
    let (client, request) = builder.build_split();
    let mut request = request.map_err(|_| GatewayError::bad_request("Invalid native request"))?;
    let raw_len = request
        .body()
        .and_then(|b| b.as_bytes())
        .map_or(0, <[u8]>::len);
    if request.method() == Method::POST
        && (threshold()..=MAX_ZSTD_BODY).contains(&raw_len)
        && !request.headers().contains_key(header::CONTENT_ENCODING)
        && request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
        && transport_policy::allowed(&request, ZSTD, provider)
    {
        if let (Ok(slot), Some(body)) = (
            ENCODERS.try_acquire(),
            request.try_clone().and_then(|mut r| r.body_mut().take()),
        ) {
            // reqwest's reusable Body is a shared Bytes handle, never copy the
            // input just to try compression. Drop of the receiver cancels work.
            let (send, receive) = tokio::sync::oneshot::channel();
            let start = Instant::now();
            tokio::task::spawn_blocking(move || {
                let _slot = slot;
                let result = body
                    .as_bytes()
                    .and_then(|raw| compress(raw, || send.is_closed()));
                let _ = send.send(result);
            });
            let result = tokio::time::timeout(std::time::Duration::from_secs(5), receive).await;
            entity.compression_us = start.elapsed().as_micros() as u64;
            if let Ok(Ok(Some(wire))) = result {
                entity.decoded = Some(raw_len as u64);
                *request.body_mut() = Some(wire.into());
                let h = request.headers_mut();
                h.remove(header::CONTENT_LENGTH);
                h.remove(header::TRANSFER_ENCODING);
                h.insert(
                    header::CONTENT_ENCODING,
                    header::HeaderValue::from_static("zstd"),
                );
                h.insert(
                    header::CONTENT_TYPE,
                    header::HeaderValue::from_static("application/json"),
                );
            }
        }
    }
    Ok(RequestBuilder::from_parts(client, request))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_zstd_compresses_only_useful_bounded_exact_entities() {
        let body = (0..1000)
            .map(|id| format!(r#"{{ "id": {id}, "text": "line\n工具" }}"#))
            .collect::<String>();
        let wire = compress(body.as_bytes(), || false).unwrap();
        assert!(wire.len() < body.len());
        assert_eq!(
            zstd::bulk::decompress(&wire, body.len()).unwrap(),
            body.as_bytes()
        );
        assert!(compress(b"{}", || false).is_none());
        assert!(compress(&vec![0u8; 100000], || false).is_none());
        assert!(compress(body.as_bytes(), || true).is_none());
    }
}
