//! Direct buffered HTTP execution for native Gemini `:countTokens` and
//! Anthropic Claude `POST /v1/messages/count_tokens`.

use std::collections::HashMap;

use futures::StreamExt;
use rquest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;

use super::*;
use crate::protocol::{
    claude_wire, codex_wire::NativeRequestWire, request_profile::RequestClientProfile,
};
use crate::traffic::profiled::{self, Budget};

const MAX_TOKEN_COUNT_RESPONSE_BYTES: usize = 1024 * 1024;

impl UpstreamClient {
    pub async fn execute_gemini_count_tokens(
        &self,
        payload: &ProviderAccountPayload,
        req: &CanonicalRelayRequest,
        model: &str,
        extra_headers: Option<&HashMap<String, String>>,
    ) -> (Option<u16>, Result<Value, GatewayError>) {
        let prepared = (|| -> Result<(RequestPlan, HeaderMap, String), GatewayError> {
            let flow = crate::protocol::call_flow::prepare(payload)?;
            let resolved = flow.payload.as_ref();
            let plan = crate::protocol::token_counting::gemini::build_upstream_plan(
                resolved,
                &req.raw_body,
                model,
            )?;
            let mut headers = crate::upstream::headers::build_inference_headers(
                resolved,
                req,
                model,
                extra_headers,
            );
            crate::upstream::vertex_express::finalize_headers(resolved, &plan, &mut headers)?;
            crate::upstream::vertex_oauth::finalize_headers(resolved, &plan, &mut headers)?;
            Ok((plan, headers, resolved.adapter.clone()))
        })();
        let (plan, headers, adapter) = match prepared {
            Ok(items) => items,
            Err(error) => return (None, Err(error)),
        };

        let mut builder = self
            .http
            .request(plan.method.clone(), &plan.url)
            .redirect(rquest::redirect::Policy::none())
            .headers(headers)
            .timeout(self.timeout);
        if !plan.query.is_empty() {
            builder = builder.query(&plan.query);
        }
        if let Some(body) = &plan.body {
            builder = builder.json(body);
        }

        crate::debug_audit::plan(plan.body.as_ref());
        crate::debug_audit::profiled(&builder);
        let response = match profiled::send(builder, Budget::Total(self.timeout)).await {
            Ok(resp) => crate::debug_audit::response(resp),
            Err(err) => return (None, Err(classify_network_error(&err, Some(&adapter)))),
        };
        let status = response.status().as_u16();
        if !response.status().is_success() {
            let err = crate::upstream::response_error::classify_response_error(
                response,
                &adapter,
                "upstream Gemini countTokens error body",
            )
            .await;
            return (Some(status), Err(err));
        }

        let parsed = read_bounded_json(response, &adapter)
            .await
            .and_then(crate::protocol::token_counting::gemini::validate_response);
        (Some(status), parsed)
    }

    pub async fn execute_anthropic_count_tokens(
        &self,
        payload: &ProviderAccountPayload,
        req: &CanonicalRelayRequest,
        model: &str,
        extra_headers: Option<&HashMap<String, String>>,
        wire: Option<&NativeRequestWire>,
    ) -> (Option<u16>, Result<Value, GatewayError>) {
        let prepared =
            (|| -> Result<(RequestPlan, HeaderMap, url::Url, bool, bool, String), GatewayError> {
                let flow = crate::protocol::call_flow::prepare(payload)?;
                let resolved = flow.payload.as_ref();
                let mut plan = crate::protocol::token_counting::anthropic::build_upstream_plan(
                    resolved,
                    &req.raw_body,
                    model,
                )?;
                let mut merged_extra = extra_headers.cloned().unwrap_or_default();
                merge_anthropic_betas(resolved, &mut merged_extra);

                if !flow.executor_owns_fingerprint {
                    crate::upstream::request_profile::apply_cpa_plan(
                        resolved, req, model, &mut plan,
                    );
                }
                let mut headers = crate::upstream::headers::build_inference_headers(
                    resolved,
                    req,
                    model,
                    Some(&merged_extra),
                );
                finalize_anthropic_beta_header(&mut headers, resolved, Some(&merged_extra));
                if resolved.request_client_profile == Some(RequestClientProfile::CpaClaudeCode) {
                    let mut scratch_plan = RequestPlan {
                        method: plan.method.clone(),
                        url: plan.url.clone(),
                        query: plan.query.clone(),
                        body: plan.body.clone(),
                        response_kind: plan.response_kind,
                    };
                    crate::upstream::request_profile::prepare_cpa_full(
                        resolved,
                        req,
                        &mut scratch_plan,
                    )?;
                    crate::upstream::request_profile::finalize_cpa_full_headers(
                        resolved,
                        &scratch_plan,
                        &mut headers,
                    )?;
                }
                headers.insert("accept", HeaderValue::from_static("application/json"));
                if wire.is_some_and(|w| !w.client_request_id)
                    && !resolved
                        .headers
                        .keys()
                        .any(|k| k.eq_ignore_ascii_case("x-request-id"))
                {
                    headers.remove("x-request-id");
                }
                let reference_identity = headers
                    .get("user-agent")
                    .is_some_and(|v| v == claude_wire::USER_AGENT);
                let use_plain = reference_identity
                    || resolved
                        .request_client_profile
                        .unwrap_or_default()
                        .uses_claude(model, req.requested_model.as_deref())
                    || resolved.request_client_profile.unwrap_or_default().is_cpa();

                let mut url = url::Url::parse(&plan.url)
                    .map_err(|_| GatewayError::bad_request("Invalid upstream URL"))?;
                if let Some(query) = wire.and_then(|w| w.query.as_deref()) {
                    let query = claude_wire::query(query).map_err(GatewayError::bad_request)?;
                    let has_base_beta = url.query().is_some_and(|base| {
                        url::form_urlencoded::parse(base.as_bytes()).any(|(key, _)| key == "beta")
                    });
                    if !has_base_beta {
                        let merged = match url.query() {
                            Some(base) if !base.is_empty() => format!("{base}&{query}"),
                            _ => query.to_owned(),
                        };
                        url.set_query(Some(&merged));
                    }
                }
                let ordered = order_claude_headers(headers, extra_headers, wire);
                Ok((
                    plan,
                    ordered,
                    url,
                    reference_identity,
                    use_plain,
                    resolved.adapter.clone(),
                ))
            })();

        let (plan, headers, url, reference_identity, use_plain, adapter) = match prepared {
            Ok(items) => items,
            Err(error) => return (None, Err(error)),
        };

        let client: &rquest::Client = if reference_identity {
            &self.native_claude_http
        } else if use_plain {
            &self.plain_http
        } else {
            &self.http
        };
        let mut builder = client
            .request(plan.method.clone(), url.as_str())
            .redirect(rquest::redirect::Policy::none())
            .headers(headers)
            .timeout(self.timeout);
        if reference_identity {
            let mut original = rquest::header::OrigHeaderMap::new();
            for name in claude_wire::HEADER_ORDER {
                original.insert(*name);
            }
            builder = builder.orig_headers(original);
        }
        if !plan.query.is_empty() {
            builder = builder.query(&plan.query);
        }
        if let Some(body) = &plan.body {
            builder = match wire.and_then(|w| w.unchanged_body(body)) {
                Some(bytes) => builder.body(bytes),
                None => builder.json(body),
            };
        }

        crate::debug_audit::plan(plan.body.as_ref());
        crate::debug_audit::profiled(&builder);
        let response = match profiled::send(builder, Budget::Total(self.timeout)).await {
            Ok(resp) => crate::debug_audit::response(resp),
            Err(err) => return (None, Err(classify_network_error(&err, Some(&adapter)))),
        };
        let status = response.status().as_u16();
        if !response.status().is_success() {
            let err = crate::upstream::response_error::classify_response_error(
                response,
                &adapter,
                "upstream Anthropic count_tokens error body",
            )
            .await;
            return (Some(status), Err(err));
        }

        let parsed = read_bounded_json(response, &adapter)
            .await
            .and_then(crate::protocol::token_counting::anthropic::validate_response);
        (Some(status), parsed)
    }
}

fn push_unique_betas(items: &mut Vec<String>, raw: &str) {
    for beta in raw.split(',') {
        let trimmed = beta.trim();
        if !trimmed.is_empty() && !items.iter().any(|existing| existing == trimmed) {
            items.push(trimmed.to_string());
        }
    }
}

fn merge_anthropic_betas(payload: &ProviderAccountPayload, extra: &mut HashMap<String, String>) {
    let mut items: Vec<String> = Vec::new();
    if let Some(configured) = &payload.beta_headers {
        for beta in configured {
            push_unique_betas(&mut items, beta);
        }
    }
    for (name, value) in &payload.headers {
        if name.eq_ignore_ascii_case("anthropic-beta") {
            push_unique_betas(&mut items, value);
        }
    }
    for (name, value) in extra.iter() {
        if name.eq_ignore_ascii_case("anthropic-beta") {
            push_unique_betas(&mut items, value);
        }
    }
    if !items.is_empty() {
        extra.insert("anthropic-beta".to_string(), items.join(","));
    }
}

fn finalize_anthropic_beta_header(
    headers: &mut HeaderMap,
    payload: &ProviderAccountPayload,
    extra: Option<&HashMap<String, String>>,
) {
    let mut items: Vec<String> = Vec::new();
    if let Some(configured) = &payload.beta_headers {
        for beta in configured {
            push_unique_betas(&mut items, beta);
        }
    }
    for (name, value) in &payload.headers {
        if name.eq_ignore_ascii_case("anthropic-beta") {
            push_unique_betas(&mut items, value);
        }
    }
    if let Some(extra_map) = extra {
        for (name, value) in extra_map {
            if name.eq_ignore_ascii_case("anthropic-beta") {
                push_unique_betas(&mut items, value);
            }
        }
    }
    if let Some(current) = headers.get("anthropic-beta").and_then(|v| v.to_str().ok()) {
        push_unique_betas(&mut items, current);
    }
    if !items.is_empty() {
        if let Ok(val) = HeaderValue::from_str(&items.join(",")) {
            headers.insert(HeaderName::from_static("anthropic-beta"), val);
        }
    }
}

fn order_claude_headers(
    mut headers: HeaderMap,
    extra: Option<&HashMap<String, String>>,
    wire: Option<&NativeRequestWire>,
) -> HeaderMap {
    let fallback = [
        "accept",
        "content-type",
        "user-agent",
        "x-claude-code-session-id",
        "x-stainless-arch",
        "x-stainless-lang",
        "x-stainless-os",
        "x-stainless-package-version",
        "x-stainless-retry-count",
        "x-stainless-runtime",
        "x-stainless-runtime-version",
        "x-stainless-timeout",
        "anthropic-beta",
        "anthropic-dangerous-direct-browser-access",
        "anthropic-version",
        "x-api-key",
        "x-app",
    ];
    let native = extra
        .and_then(|h| h.get("user-agent").zip(h.get("x-app")))
        .is_some_and(|(ua, app)| claude_wire::identity(ua, app));
    let order: Vec<&str> = if native {
        wire.map(|w| w.header_order.iter().map(String::as_str).collect())
            .unwrap_or_else(|| fallback.to_vec())
    } else {
        fallback.to_vec()
    };
    let mut ordered = HeaderMap::new();
    for name in order {
        if let Some(value) = headers.remove(name) {
            if let Ok(header_name) = HeaderName::from_bytes(name.as_bytes()) {
                ordered.insert(header_name, value);
            }
        }
    }
    ordered.extend(headers);
    ordered
}

async fn read_bounded_json(
    response: rquest::Response,
    provider: &str,
) -> Result<Value, GatewayError> {
    if response
        .content_length()
        .is_some_and(|len| len > MAX_TOKEN_COUNT_RESPONSE_BYTES as u64)
    {
        return Err(GatewayError::server_error(
            "Upstream token-counting response exceeded maximum allowed size",
        )
        .with_code("upstream_body_too_large"));
    }
    let mut buf = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| classify_network_error(&e, Some(provider)))?;
        if buf.len().saturating_add(chunk.len()) > MAX_TOKEN_COUNT_RESPONSE_BYTES {
            return Err(GatewayError::server_error(
                "Upstream token-counting response exceeded maximum allowed size",
            )
            .with_code("upstream_body_too_large"));
        }
        buf.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&buf).map_err(|_| {
        GatewayError::server_error("Upstream token-counting response is not valid JSON")
            .with_code("invalid_count_tokens_response")
    })
}
