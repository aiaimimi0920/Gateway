//! Read-only Token Factory daily `pts` usage lookup.
//! Never converts `daily_cost_*_usd` fields to cash USD or defaults unknown quotas to zero.
use super::*;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

const MAX_USAGE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AmdRadeonPointsQuota {
    pub unit: &'static str,
    pub rpm_limit: Option<u64>,
    pub daily_limit_pts: f64,
    pub daily_used_pts: f64,
    pub daily_remaining_pts: f64,
    pub daily_reset_timezone: Option<String>,
    pub daily_reset_at: Option<String>,
    pub today_requests: Option<u64>,
    pub today_total_tokens: Option<u64>,
}

fn unavailable(message: &str) -> GatewayError {
    GatewayError::service_unavailable(message).with_code("amd_radeon_usage_unavailable")
}

fn finite_non_negative(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

pub(crate) fn parse_usage(value: &Value) -> Result<AmdRadeonPointsQuota, GatewayError> {
    if !value.is_object() || value.get("error").is_some_and(|v| !v.is_null()) {
        return Err(unavailable(
            "AMD Radeon usage endpoint returned an invalid response; remaining points are unknown.",
        ));
    }
    let daily_limit_pts = finite_non_negative(&value["daily_cost_limit_usd"]).ok_or_else(|| {
        unavailable("AMD Radeon did not report daily_cost_limit_usd; remaining points are unknown.")
    })?;
    let daily_used_pts = finite_non_negative(&value["daily_cost_used_usd"]).ok_or_else(|| {
        unavailable("AMD Radeon did not report daily_cost_used_usd; remaining points are unknown.")
    })?;
    let daily_remaining_pts =
        finite_non_negative(&value["daily_cost_remaining_usd"]).ok_or_else(|| {
            unavailable(
                "AMD Radeon did not report daily_cost_remaining_usd; remaining points are unknown.",
            )
        })?;
    Ok(AmdRadeonPointsQuota {
        unit: "pts",
        rpm_limit: value["rpm_limit"].as_u64(),
        daily_limit_pts,
        daily_used_pts,
        daily_remaining_pts,
        daily_reset_timezone: value["daily_reset_timezone"].as_str().map(str::to_owned),
        daily_reset_at: value["daily_reset_at"].as_str().map(str::to_owned),
        today_requests: value["today"]["requests"].as_u64(),
        today_total_tokens: value["today"]["total_tokens"].as_u64(),
    })
}

pub(crate) async fn fetch_usage(key: &str) -> Result<AmdRadeonPointsQuota, GatewayError> {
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
        (
            client,
            format!("{origin}/radeon/api/v1/usage?include_recent=false"),
        )
    } else {
        let client = crate::http_client::builder()
            .redirect(rquest::redirect::Policy::none())
            .build()
            .map_err(|_| unavailable("Cannot build AMD Radeon usage HTTP client."))?;
        (client, USAGE_URL.to_owned())
    };
    #[cfg(not(test))]
    let (client, url) = (
        crate::http_client::builder()
            .redirect(rquest::redirect::Policy::none())
            .build()
            .map_err(|_| unavailable("Cannot build AMD Radeon usage HTTP client."))?,
        USAGE_URL.to_owned(),
    );

    let response = client
        .get(&url)
        .default_headers(false)
        .bearer_auth(key)
        .header("accept", "application/json")
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|_| {
            unavailable("AMD Radeon usage request failed; remaining points are unknown.")
        })?;
    if !response.status().is_success() {
        return Err(crate::upstream::response_error::classify_response_error(
            response,
            PROFILE,
            "AMD Radeon usage HTTP error",
        )
        .await);
    }
    let bytes =
        crate::protocol::upstream_body::collect_bounded_upstream_stream_with_limit_and_provider(
            response.bytes_stream(),
            "AMD Radeon usage",
            MAX_USAGE_BYTES,
            Some(PROFILE),
        )
        .await
        .map_err(|_| unavailable("AMD Radeon usage response exceeded size limit or truncated."))?;
    let value = crate::protocol::unique_json::parse(&bytes)
        .map_err(|_| unavailable("AMD Radeon usage response is not valid JSON."))?;
    parse_usage(&value)
}
