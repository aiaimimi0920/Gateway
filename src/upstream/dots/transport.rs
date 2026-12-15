//! 固定产品端点的有界 HTTP JSON RPC；测试 seam 不暴露于运行配置。
use super::{errors::check_envelope, failure, stop};
use crate::{
    error::{classify_network_error, GatewayError},
    protocol::dots,
    routing::candidate::ProviderAccountPayload,
};
use futures::{Stream, StreamExt};
use serde_json::{json, Value};
use std::{pin::Pin, time::Duration};

const BODY_LIMIT: usize = 2 * 1024 * 1024;
// ASB lifecycle echoes can contain 2 MiB of base64-expanded images plus escaped
// tool text (up to 1 MiB before JSON escaping). Unary receipts remain small.
const LINE_LIMIT: usize = 10 * 1024 * 1024;
const STREAM_LIMIT: usize = 16 * 1024 * 1024;
type BodyStream = Pin<Box<dyn Stream<Item = Result<bytes::Bytes, rquest::Error>> + Send>>;

#[derive(Clone)]
pub(super) struct Rpc {
    http: rquest::Client,
    endpoint: String,
    token: String,
    account: Option<String>,
    timeout: Duration,
}

impl Rpc {
    pub(super) fn new(
        http: &rquest::Client,
        timeout: Duration,
        payload: &ProviderAccountPayload,
        endpoint: &str,
    ) -> Result<Self, GatewayError> {
        dots::validate(payload).map_err(stop)?;
        if payload.api_key.is_empty() {
            return Err(stop(GatewayError::unauthorized("Dots 缺少 Access Token。")));
        }
        let account = payload.headers.iter().find_map(|(name, value)| {
            name.eq_ignore_ascii_case("chatgpt-account-id")
                .then(|| value.clone())
        });
        Ok(Self {
            http: http.clone(),
            endpoint: endpoint.into(),
            token: payload.api_key.clone(),
            account,
            timeout,
        })
    }

    async fn send(
        &self,
        service: &str,
        method: &str,
        request: Value,
        attach: bool,
    ) -> Result<rquest::Response, GatewayError> {
        let payload = serde_json::to_vec(&json!({
            "method":format!("/oaiproto.codex_app_server_backend.{service}/{method}"),
            "request":request
        }))
        .map_err(|_| dots::unsupported())?;
        let len = payload.len();
        let one_shot =
            futures::stream::once(
                async move { Ok::<_, std::io::Error>(bytes::Bytes::from(payload)) },
            );
        let mut builder = self
            .http
            .post(&self.endpoint)
            // This channel owns its credentials; inherited shared-client headers do not.
            .default_headers(false)
            .redirect(rquest::redirect::Policy::none())
            // An Attach may stay parked between tool calls, but never indefinitely.
            .timeout(if attach {
                Duration::from_secs(600)
            } else {
                self.timeout
            })
            .bearer_auth(&self.token)
            .header("X-OpenAI-Product-Sku", "codex")
            .header("originator", "Codex Desktop")
            .header("User-Agent", "neuro-gateway-dots/1")
            .header(
                "Accept",
                if attach {
                    "application/x-ndjson"
                } else {
                    "application/json"
                },
            )
            .header("Content-Type", "application/json")
            .header("Content-Length", len.to_string())
            .body(rquest::Body::wrap_stream(one_shot));
        if let Some(account) = &self.account {
            builder = builder.header("ChatGPT-Account-Id", account);
        }
        let response = builder
            .send()
            .await
            .map_err(|error| stop(classify_network_error(&error, Some(dots::ADAPTER))))?;
        if !response.status().is_success() {
            return Err(stop(
                crate::upstream::response_error::classify_response_error(
                    response,
                    dots::ADAPTER,
                    "Dots RPC failed",
                )
                .await,
            ));
        }
        Ok(response)
    }

    async fn unary(
        &self,
        service: &str,
        method: &str,
        request: Value,
    ) -> Result<Value, GatewayError> {
        let response = self.send(service, method, request, false).await?;
        let text = crate::protocol::upstream_body::collect_bounded_upstream_text_with_limit(
            response,
            "Dots RPC response",
            BODY_LIMIT,
        )
        .await
        .map_err(stop)?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|_| failure("dots_rpc_invalid", "Dots RPC 返回无效 JSON。"))?;
        if !value.is_object() {
            return Err(failure("dots_rpc_invalid", "Dots RPC 返回非对象。"));
        }
        check_envelope(&value)?;
        Ok(value)
    }

    pub(super) async fn thread(&self, method: &str, request: Value) -> Result<Value, GatewayError> {
        self.unary("ThreadService", method, request).await
    }

    pub(super) async fn discovery(
        &self,
        method: &str,
        request: Value,
    ) -> Result<Value, GatewayError> {
        self.unary("DiscoveryService", method, request).await
    }

    pub(super) async fn attach(&self, thread: &str) -> Result<Ndjson, GatewayError> {
        let response = self
            .send("ThreadService", "Attach", json!({"threadId":thread}), true)
            .await?;
        let valid_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| {
                v.split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .eq_ignore_ascii_case("application/x-ndjson")
            });
        if !valid_type {
            return Err(failure(
                "dots_attach_content_type",
                "Dots Attach 未返回 NDJSON。",
            ));
        }
        Ok(Ndjson {
            stream: Box::pin(response.bytes_stream()),
            pending: Vec::new(),
            offset: 0,
            scanned: 0,
            consumed: 0,
        })
    }
}

pub(super) struct Ndjson {
    stream: BodyStream,
    pending: Vec<u8>,
    offset: usize,
    scanned: usize,
    consumed: usize,
}

impl Ndjson {
    #[cfg(test)]
    pub(super) fn buffered_for_test(values: &[Value]) -> Self {
        Self {
            stream: Box::pin(futures::stream::empty()),
            pending: values
                .iter()
                .map(|value| format!("{value}\n"))
                .collect::<String>()
                .into_bytes(),
            offset: 0,
            scanned: 0,
            consumed: 0,
        }
    }

    pub(super) async fn next(&mut self) -> Result<Option<Value>, GatewayError> {
        loop {
            if let Some(position) = self.pending[self.scanned..]
                .iter()
                .position(|byte| *byte == b'\n')
            {
                let end = self.scanned - self.offset + position;
                if end > LINE_LIMIT {
                    return Err(failure("dots_line_too_large", "Dots NDJSON 行超限。"));
                }
                let begin = self.offset;
                self.offset += end + 1;
                self.scanned = self.offset;
                let line = &self.pending[begin..self.offset];
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                return serde_json::from_slice(line)
                    .map(Some)
                    .map_err(|_| failure("dots_ndjson_invalid", "Dots NDJSON 无效。"));
            }
            if self.offset > 0 {
                self.pending.drain(..self.offset);
                self.offset = 0;
            }
            // Each byte is searched once even if a large line arrives byte by byte.
            self.scanned = self.pending.len();
            if self.pending.len() > LINE_LIMIT {
                return Err(failure("dots_line_too_large", "Dots NDJSON 行超限。"));
            }
            match self.stream.next().await {
                Some(Ok(chunk)) => {
                    self.consumed = self.consumed.saturating_add(chunk.len());
                    if self.consumed > STREAM_LIMIT {
                        return Err(failure("dots_stream_too_large", "Dots 响应总量超限。"));
                    }
                    self.pending.extend_from_slice(&chunk);
                }
                Some(Err(error)) => {
                    return Err(stop(classify_network_error(&error, Some(dots::ADAPTER))))
                }
                None if self.pending.iter().all(u8::is_ascii_whitespace) => {
                    self.pending.clear();
                    self.scanned = 0;
                    return Ok(None);
                }
                None => {
                    let line = std::mem::take(&mut self.pending);
                    self.scanned = 0;
                    return serde_json::from_slice(&line)
                        .map(Some)
                        .map_err(|_| failure("dots_ndjson_invalid", "Dots NDJSON 尾行无效。"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dots_unary_error_envelopes_preserve_outer_status() {
        use axum::{routing::post, Json, Router};
        for value in [
            json!({"code":8,"error":{"message":"fixture backoff"}}),
            json!({"httpStatus":429,"error":{"code":null}}),
            json!({"message":r#"{"code":8,"error":{"code":"UNKNOWN"}}"#,"error":{}}),
            json!({"error":{"message":r#"{"error":{"code":"RESOURCE_EXHAUSTED"}}"#}}),
            json!({"result":{"httpStatus":429,"error":{"message":"fixture backoff"}}}),
            json!({"result":{"code":8,"error":{"code":null}}}),
            json!({"result":{"code":"RESOURCE_EXHAUSTED"}}),
        ] {
            let app = Router::new().route("/grpc", post(move || async move { Json(value) }));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint = format!("http://{}/grpc", listener.local_addr().unwrap());
            let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            let rpc = Rpc::new(
                &rquest::Client::builder().no_proxy().build().unwrap(),
                Duration::from_secs(3),
                &super::super::tests::payload(),
                &endpoint,
            )
            .unwrap();
            let error = rpc.discovery("ListModels", json!({})).await.unwrap_err();
            task.abort();
            assert_eq!(error.http_status, Some(429));
            assert!(!error.retryable);
            assert!(matches!(
                error.fallback_hint,
                crate::error::FallbackHint::Abort { .. }
            ));
        }
    }

    #[tokio::test]
    async fn dots_unary_null_errors_and_ok_codes_do_not_rewrite_success_receipts() {
        use axum::{routing::post, Json, Router};
        for value in [
            json!({"error":null,"code":0,"turnId":"turn-fixture"}),
            json!({"result":{"error":null,"code":"OK"},"turnId":"turn-fixture"}),
        ] {
            let expected = value.clone();
            let app = Router::new().route("/grpc", post(move || async move { Json(value) }));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint = format!("http://{}/grpc", listener.local_addr().unwrap());
            let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            let rpc = Rpc::new(
                &rquest::Client::builder().no_proxy().build().unwrap(),
                Duration::from_secs(3),
                &super::super::tests::payload(),
                &endpoint,
            )
            .unwrap();
            let receipt = rpc.thread("SteerTurn", json!({})).await.unwrap();
            task.abort();
            assert_eq!(receipt, expected);
        }
    }

    fn decoder(parts: Vec<bytes::Bytes>) -> Ndjson {
        Ndjson {
            stream: Box::pin(futures::stream::iter(parts.into_iter().map(Ok))),
            pending: Vec::new(),
            offset: 0,
            scanned: 0,
            consumed: 0,
        }
    }

    #[tokio::test]
    async fn dots_ndjson_chunk_boundaries_utf8_and_final_tail() {
        let body = "{\"text\":\"世界\"}\n{\"x\":2}";
        let split = body.find('世').unwrap() + 1;
        let mut wire = decoder(vec![
            bytes::Bytes::copy_from_slice(&body.as_bytes()[..split]),
            bytes::Bytes::copy_from_slice(&body.as_bytes()[split..]),
        ]);
        assert_eq!(wire.next().await.unwrap().unwrap()["text"], "世界");
        assert_eq!(wire.next().await.unwrap().unwrap()["x"], 2);
        assert!(wire.next().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn dots_ndjson_whitespace_tail_matches_newline_terminated_heartbeat() {
        for tail in [b" \t\r".as_slice(), b" \t\r\n".as_slice()] {
            let mut wire = decoder(vec![
                bytes::Bytes::from_static(b"{}\n"),
                bytes::Bytes::copy_from_slice(tail),
            ]);
            assert_eq!(wire.next().await.unwrap(), Some(json!({})));
            assert!(wire.next().await.unwrap().is_none());
            assert!(wire.next().await.unwrap().is_none());
        }
        let mut invalid = decoder(vec![bytes::Bytes::from_static(b"{}\n {")]);
        assert_eq!(invalid.next().await.unwrap(), Some(json!({})));
        assert_eq!(
            invalid.next().await.unwrap_err().code.as_deref(),
            Some("dots_ndjson_invalid")
        );
    }

    #[tokio::test]
    async fn dots_ndjson_invalid_utf8_line_and_total_limits_are_errors() {
        assert!(decoder(vec![bytes::Bytes::from_static(&[0xff, b'\n'])])
            .next()
            .await
            .is_err());
        let mut oversized = decoder(vec![bytes::Bytes::from(vec![b'x'; LINE_LIMIT + 1])]);
        assert_eq!(
            oversized.next().await.unwrap_err().code.as_deref(),
            Some("dots_line_too_large")
        );
        let mut total = decoder(vec![bytes::Bytes::from_static(b"{}\n")]);
        total.consumed = STREAM_LIMIT;
        assert_eq!(
            total.next().await.unwrap_err().code.as_deref(),
            Some("dots_stream_too_large")
        );
    }

    #[tokio::test]
    async fn dots_ndjson_many_small_chunks_do_not_rescan_prior_bytes() {
        let body = "{\"message\":\"many small chunks\"}\n{}\n";
        let mut wire = decoder(
            body.bytes()
                .map(|byte| bytes::Bytes::from(vec![byte]))
                .collect(),
        );
        assert_eq!(
            wire.next().await.unwrap().unwrap()["message"],
            "many small chunks"
        );
        assert_eq!(wire.next().await.unwrap().unwrap(), json!({}));
        assert!(wire.next().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn dots_ndjson_media_echo_line_budget_is_distinct_from_unary_and_total_limits() {
        for newline in [false, true] {
            for size in [BODY_LIMIT + 1, LINE_LIMIT, LINE_LIMIT + 1] {
                let mut line = format!("{{\"image\":\"{}\"}}", "x".repeat(size - 12));
                assert_eq!(line.len(), size);
                if newline {
                    line.push('\n');
                }
                let split = line.len() / 2;
                let mut wire = decoder(vec![
                    bytes::Bytes::copy_from_slice(&line.as_bytes()[..split]),
                    bytes::Bytes::copy_from_slice(&line.as_bytes()[split..]),
                ]);
                if size > LINE_LIMIT {
                    assert_eq!(
                        wire.next().await.unwrap_err().code.as_deref(),
                        Some("dots_line_too_large")
                    );
                } else {
                    assert!(wire.next().await.unwrap().unwrap()["image"].is_string());
                    assert!(wire.next().await.unwrap().is_none());
                }
            }
        }
        let line = bytes::Bytes::from(format!("{{\"x\":\"{}\"}}\n", "x".repeat(9 * 1024 * 1024)));
        let mut wire = decoder(vec![line.clone(), line]);
        assert!(wire.next().await.unwrap().is_some());
        assert_eq!(
            wire.next().await.unwrap_err().code.as_deref(),
            Some("dots_stream_too_large")
        );
    }
}
