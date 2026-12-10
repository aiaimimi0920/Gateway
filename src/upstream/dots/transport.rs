//! 固定产品端点的有界 HTTP JSON RPC；测试 seam 不暴露于运行配置。
use super::{errors::rpc_error, failure, stop};
use crate::{
    error::{classify_network_error, GatewayError},
    protocol::dots,
    routing::candidate::ProviderAccountPayload,
};
use futures::{Stream, StreamExt};
use serde_json::{json, Value};
use std::{pin::Pin, time::Duration};

const BODY_LIMIT: usize = 2 * 1024 * 1024;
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
            .json(&json!({
                "method":format!("/oaiproto.codex_app_server_backend.{service}/{method}"),
                "request":request
            }));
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
        if let Some(error) = value.get("error").filter(|error| !error.is_null()) {
            return Err(rpc_error(error));
        }
        if let Some(code) = value.get("code") {
            if !code.is_null() && code != 0 && code != "OK" {
                return Err(rpc_error(&value));
            }
        }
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
    pub(super) async fn next(&mut self) -> Result<Option<Value>, GatewayError> {
        loop {
            if let Some(position) = self.pending[self.scanned..]
                .iter()
                .position(|byte| *byte == b'\n')
            {
                let end = self.scanned - self.offset + position;
                if end > BODY_LIMIT {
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
            if self.pending.len() > BODY_LIMIT {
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
                None if self.pending.is_empty() => return Ok(None),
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
    async fn dots_ndjson_invalid_utf8_line_and_total_limits_are_errors() {
        assert!(decoder(vec![bytes::Bytes::from_static(&[0xff, b'\n'])])
            .next()
            .await
            .is_err());
        let mut oversized = decoder(vec![bytes::Bytes::from(vec![b'x'; BODY_LIMIT + 1])]);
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
}
