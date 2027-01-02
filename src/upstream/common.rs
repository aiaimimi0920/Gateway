use std::time::Duration;

use rquest::header::{HeaderMap, HeaderName, HeaderValue};
use rquest::Method;
use rquest::{Client, RequestBuilder};
use serde_json::Value;

use crate::protocol::canonical::EndpointKind;
use crate::upstream::openai_compatible_common::decode_raw_request_body;

#[derive(Debug)]
pub struct RequestPlan {
    pub method: Method,
    pub url: String,
    pub query: Vec<(String, String)>,
    pub body: Option<Value>,
    pub response_kind: EndpointKind,
}

/// Explicit paths are base-relative. Only inferred paths deduplicate `/v1`.
pub(crate) fn responses_path(payload: &crate::routing::candidate::ProviderAccountPayload) -> &str {
    payload.responses_path.as_deref().unwrap_or_else(|| {
        if payload.base_url.trim_end_matches('/').ends_with("/v1") {
            "/responses"
        } else {
            "/v1/responses"
        }
    })
}

pub fn insert_header_map_value(headers: &mut HeaderMap, name: &str, value: &str) {
    if let (Ok(header_name), Ok(header_value)) = (
        HeaderName::from_bytes(name.as_bytes()),
        HeaderValue::from_str(value),
    ) {
        headers.insert(header_name, header_value);
    }
}

pub fn merge_model_and_stream_into_body(body: Value, model: &str, stream: Option<bool>) -> Value {
    let mut raw = body;
    if let Value::Object(ref mut map) = raw {
        map.insert("model".to_string(), Value::String(model.to_string()));
        if let Some(stream) = stream {
            map.insert("stream".to_string(), Value::Bool(stream));
        }
    }
    raw
}

pub(crate) fn build_request_builder_from_plan(
    http: &Client,
    timeout: Duration,
    plan: &RequestPlan,
    headers: HeaderMap,
) -> RequestBuilder {
    build_request_builder_with_body(http, timeout, plan, headers, None)
}

pub(crate) fn is_streaming_request(plan: &RequestPlan, headers: &HeaderMap) -> bool {
    if plan
        .body
        .as_ref()
        .and_then(|body| body.get("stream"))
        .and_then(Value::as_bool)
        == Some(true)
    {
        return true;
    }
    if headers
        .get(rquest::header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|accept| {
            accept.contains("text/event-stream")
                || accept.contains("application/vnd.amazon.eventstream")
        })
        || headers.contains_key("x-dashscope-sse")
    {
        return true;
    }
    plan.url.contains(":streamGenerateContent")
        || plan.url.ends_with("/converse-stream")
        || plan
            .query
            .iter()
            .any(|(key, value)| key == "alt" && value.eq_ignore_ascii_case("sse"))
}

pub(crate) fn build_request_builder_with_body(
    http: &Client,
    timeout: Duration,
    plan: &RequestPlan,
    headers: HeaderMap,
    prepared_json: Option<Vec<u8>>,
) -> RequestBuilder {
    // A software profile must not acquire unrelated Chrome identity from the pool.
    // This only controls default HTTP headers, not TLS, credentials or routing.
    let streaming = is_streaming_request(plan, &headers);
    let workbuddy = crate::upstream::request_profile::is_workbuddy_identity(&headers);
    let cpa = crate::upstream::request_profile::is_cpa_identity(&headers);
    let use_defaults = !workbuddy && !cpa;
    let (headers, original) = if cpa {
        let (headers, original) = crate::upstream::request_profile::order_cpa_headers(headers);
        (headers, Some(original))
    } else if !workbuddy {
        (headers, None)
    } else {
        let (headers, original) =
            crate::upstream::request_profile::order_workbuddy_headers(headers);
        (headers, Some(original))
    };
    let mut builder = http
        .request(plan.method.clone(), &plan.url)
        .default_headers(use_defaults)
        .headers(headers);
    if !crate::request_wait::transport::managed() {
        // Streaming requests bound per-chunk idle reads so productive long SSE streams
        // (>120s) stay alive while stalled streams still time out on `timeout`.
        builder = if streaming {
            builder.read_timeout(timeout)
        } else {
            builder.timeout(timeout)
        };
    }
    if let Some(original) = original {
        if workbuddy {
            builder = crate::upstream::request_profile::apply_workbuddy_transport(builder);
        }
        builder = builder.orig_headers(original);
    }

    if !plan.query.is_empty() {
        builder = builder.query(&plan.query);
    }

    if let Some(bytes) = prepared_json {
        builder = builder.body(bytes);
    } else if let Some(body) = &plan.body {
        if let Some((content_type, bytes)) = decode_raw_request_body(body) {
            builder = builder
                .header(rquest::header::CONTENT_TYPE, content_type)
                .body(bytes);
        } else {
            builder = builder.json(body);
        }
    }

    builder
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use http_body_util::BodyExt;

    fn make_client() -> Client {
        Client::new()
    }

    #[test]
    fn build_request_builder_from_plan_preserves_query_headers_and_json_body() {
        let client = make_client();
        let plan = RequestPlan {
            method: Method::POST,
            url: "https://example.com/v1/test".to_string(),
            query: vec![("alpha".to_string(), "1".to_string())],
            body: Some(serde_json::json!({"hello":"world"})),
            response_kind: EndpointKind::ChatCompletions,
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            rquest::header::HeaderName::from_static("x-demo"),
            HeaderValue::from_static("demo"),
        );

        let mut request =
            build_request_builder_from_plan(&client, Duration::from_secs(5), &plan, headers)
                .build()
                .expect("request should build");

        assert_eq!(request.method(), Method::POST);
        assert_eq!(
            request.uri().to_string(),
            "https://example.com/v1/test?alpha=1"
        );
        assert_eq!(
            request
                .headers()
                .get("x-demo")
                .and_then(|value| value.to_str().ok()),
            Some("demo")
        );
        assert_eq!(
            request
                .headers()
                .get(rquest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/json")
        );
        let body = request.body_mut().take().expect("request body");
        let bytes = futures::executor::block_on(body.collect())
            .unwrap()
            .to_bytes();
        assert_eq!(bytes.as_ref(), br#"{"hello":"world"}"#);
    }

    #[test]
    fn build_request_builder_from_plan_prefers_raw_request_body_contract() {
        let client = make_client();
        let plan = RequestPlan {
            method: Method::POST,
            url: "https://example.com/v1/raw".to_string(),
            query: Vec::new(),
            body: Some(serde_json::json!({
                "__gateway_raw_body_content_type": "application/x.custom",
                "__gateway_raw_body_base64": base64::engine::general_purpose::STANDARD.encode("raw-body")
            })),
            response_kind: EndpointKind::ChatCompletions,
        };

        let mut request = build_request_builder_from_plan(
            &client,
            Duration::from_secs(5),
            &plan,
            HeaderMap::new(),
        )
        .build()
        .expect("request should build");

        assert_eq!(request.method(), Method::POST);
        assert_eq!(request.uri().to_string(), "https://example.com/v1/raw");
        assert_eq!(
            request
                .headers()
                .get(rquest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/x.custom")
        );
        let body = request.body_mut().take().expect("request body");
        let bytes = futures::executor::block_on(body.collect())
            .unwrap()
            .to_bytes();
        assert_eq!(bytes.as_ref(), b"raw-body");
    }

    #[test]
    fn streaming_detection_separates_sse_from_buffered_plans() {
        let mut buffered = RequestPlan {
            method: Method::POST,
            url: "https://example.com/v1/chat/completions".to_string(),
            query: Vec::new(),
            body: Some(serde_json::json!({"model": "gpt-4o", "stream": false})),
            response_kind: EndpointKind::ChatCompletions,
        };
        assert!(!is_streaming_request(&buffered, &HeaderMap::new()));

        buffered.body = Some(serde_json::json!({"model": "gpt-4o", "stream": true}));
        assert!(is_streaming_request(&buffered, &HeaderMap::new()));

        let gemini_stream = RequestPlan {
            method: Method::POST,
            url: "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-pro:streamGenerateContent".to_string(),
            query: vec![("alt".to_string(), "sse".to_string())],
            body: Some(serde_json::json!({"contents": []})),
            response_kind: EndpointKind::ChatCompletions,
        };
        assert!(is_streaming_request(&gemini_stream, &HeaderMap::new()));
    }
}
