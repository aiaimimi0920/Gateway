//! Discover the publisher's latest stable CLI version without account credentials or stale fallbacks.
use crate::error::GatewayError;
use futures::StreamExt;

pub(super) const URL: &str = "https://registry.npmjs.org/@openai/codex/latest";
const MAX_BYTES: usize = 64 * 1024;

pub(super) async fn fetch(client: &rquest::Client, url: &str) -> Result<String, GatewayError> {
    let response = client
        .get(url)
        .header("Accept", "application/json")
        .redirect(rquest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| unavailable())?;
    if !response.status().is_success() {
        return Err(unavailable());
    }
    let stream = response.bytes_stream();
    futures::pin_mut!(stream);
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| unavailable())?;
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(unavailable());
        }
        bytes.extend_from_slice(&chunk);
    }
    let body: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
    parse(&body).ok_or_else(unavailable)
}

fn unavailable() -> GatewayError {
    GatewayError::service_unavailable(
        "Cannot discover the latest stable Codex catalog client version; existing models were retained",
    )
}

fn parse(body: &serde_json::Value) -> Option<String> {
    if body["name"].as_str()? != "@openai/codex" {
        return None;
    }
    let version = body["version"].as_str()?;
    let parts: Vec<_> = version.split('.').collect();
    if version.len() > 32
        || parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || !part.bytes().all(|byte| byte.is_ascii_digit())
                || part.len() > 1 && part.starts_with('0')
                || part.parse::<u32>().is_err()
        })
    {
        return None;
    }
    Some(version.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_the_expected_package_and_stable_version() {
        for version in ["0.177.1", "1.0.0", "9.42.1"] {
            assert_eq!(
                parse(&serde_json::json!({"name":"@openai/codex","version":version})),
                Some(version.to_owned())
            );
        }
        for version in [
            "",
            "0.177",
            "v0.177.1",
            "0.177.1-alpha",
            "0.177.1+meta",
            "00.1.2",
            "1.2.3&x=1",
            "4294967296.0.0",
        ] {
            assert!(
                parse(&serde_json::json!({"name":"@openai/codex","version":version})).is_none()
            );
        }
        assert!(parse(&serde_json::json!({"name":"other","version":"1.2.3"})).is_none());
        assert!(parse(&serde_json::json!({"name":"@openai/codex","version":42})).is_none());
    }
}
