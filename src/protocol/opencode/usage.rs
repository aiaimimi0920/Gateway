//! Read-only OpenCode Go subscription usage lookup (`GET /inference/go/v1/usage`).
//! Parses `rolling` (5h), `weekly`, and `monthly` allowance meters without fabricating numbers.
use super::*;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

const MAX_USAGE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCodeGoWindowMeter {
    pub status: String,
    pub percent: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCodeGoUsage {
    pub rolling: OpenCodeGoWindowMeter,
    pub weekly: OpenCodeGoWindowMeter,
    pub monthly: OpenCodeGoWindowMeter,
}

fn unavailable(message: &str) -> GatewayError {
    GatewayError::service_unavailable(message).with_code("opencode_go_usage_unavailable")
}

fn parse_window(name: &str, value: &Value) -> Result<OpenCodeGoWindowMeter, GatewayError> {
    let status = value["status"]
        .as_str()
        .filter(|s| matches!(*s, "ok" | "rate-limited"))
        .ok_or_else(|| {
            unavailable(&format!(
                "OpenCode Go usage did not report a valid '{name}.status'."
            ))
        })?;
    let percent_u64 = value["percent"]
        .as_u64()
        .filter(|p| *p <= 100)
        .ok_or_else(|| {
            unavailable(&format!(
                "OpenCode Go usage did not report a valid 0..=100 '{name}.percent'."
            ))
        })?;
    let resets_at = match value.get("resetsAt") {
        None | Some(Value::Null) => None,
        Some(raw) => {
            let text = raw
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    unavailable(&format!(
                        "OpenCode Go usage reported an invalid '{name}.resetsAt'."
                    ))
                })?;
            time::OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339)
                .map_err(|_| {
                    unavailable(&format!(
                        "OpenCode Go usage '{name}.resetsAt' is not RFC3339."
                    ))
                })?;
            Some(text.to_owned())
        }
    };
    Ok(OpenCodeGoWindowMeter {
        status: status.to_owned(),
        percent: percent_u64 as u8,
        resets_at,
    })
}

pub(crate) fn parse_usage(value: &Value) -> Result<OpenCodeGoUsage, GatewayError> {
    if !value.is_object() || value.get("error").is_some_and(|v| !v.is_null()) {
        return Err(unavailable(
            "OpenCode Go usage endpoint returned an invalid response; subscription meters are unknown.",
        ));
    }
    let usage = value
        .get("usage")
        .filter(|u| u.is_object())
        .ok_or_else(|| {
            unavailable(
                "OpenCode Go usage response omitted 'usage'; subscription meters are unknown.",
            )
        })?;
    Ok(OpenCodeGoUsage {
        rolling: parse_window("rolling", &usage["rolling"])?,
        weekly: parse_window("weekly", &usage["weekly"])?,
        monthly: parse_window("monthly", &usage["monthly"])?,
    })
}

pub(crate) async fn fetch_usage(key: &str) -> Result<OpenCodeGoUsage, GatewayError> {
    if !valid_key(key) {
        return Err(invalid());
    }
    #[cfg(test)]
    let (client, url) = if let Some(origin) = super::test_support::test_origin() {
        let parsed = url::Url::parse(&origin).expect("test origin");
        assert_eq!(parsed.scheme(), "http");
        assert_eq!(parsed.host_str(), Some("127.0.0.1"));
        let client = rquest::Client::builder()
            .no_proxy()
            .redirect(rquest::redirect::Policy::none())
            .build()
            .map_err(|_| unavailable("Failed to build local test HTTP client."))?;
        (client, format!("{origin}/inference/go/v1/usage"))
    } else {
        let client = crate::http_client::builder()
            .redirect(rquest::redirect::Policy::none())
            .build()
            .map_err(|_| unavailable("Cannot build OpenCode Go usage HTTP client."))?;
        (client, GO_USAGE_URL.to_owned())
    };
    #[cfg(not(test))]
    let (client, url) = (
        crate::http_client::builder()
            .redirect(rquest::redirect::Policy::none())
            .build()
            .map_err(|_| unavailable("Cannot build OpenCode Go usage HTTP client."))?,
        GO_USAGE_URL.to_owned(),
    );

    let response = client
        .get(&url)
        .default_headers(false)
        .bearer_auth(key)
        .header("accept", "application/json")
        .header("user-agent", cli_identity::default_user_agent())
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|_| {
            unavailable("OpenCode Go usage request failed; subscription meters are unknown.")
        })?;
    if !response.status().is_success() {
        return Err(crate::upstream::response_error::classify_response_error(
            response,
            GO_PROFILE,
            "OpenCode Go usage HTTP error",
        )
        .await);
    }
    let bytes =
        crate::protocol::upstream_body::collect_bounded_upstream_stream_with_limit_and_provider(
            response.bytes_stream(),
            "OpenCode Go usage",
            MAX_USAGE_BYTES,
            Some(GO_PROFILE),
        )
        .await
        .map_err(|_| unavailable("OpenCode Go usage response exceeded size limit or truncated."))?;
    let value = crate::protocol::unique_json::parse(&bytes)
        .map_err(|_| unavailable("OpenCode Go usage response is not valid JSON."))?;
    parse_usage(&value)
}
