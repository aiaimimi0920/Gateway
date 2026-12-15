//! Fixed destinations, decoded-byte admission, one request per stage, no redirect or retry.
use std::time::{Duration, Instant};

use futures::StreamExt;
use rquest::header::HeaderMap;

use super::Fail;

const HOSTS: [&str; 4] = [
    "aistudio.google.com",
    "alkalimakersuite-pa.clients6.google.com",
    "waa-pa.clients6.google.com",
    "www.google.com",
];
pub(super) const DEFAULT_CAP: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Bootstrap,
    Rpc,
    Interpreter,
}

pub(super) struct Reply {
    pub(super) text: String,
    pub(super) headers: HeaderMap,
}

pub(super) trait Exchange {
    fn remaining(&self) -> Result<Duration, Fail>;

    async fn send(
        &self,
        stage: Stage,
        address: &str,
        headers: &[(&str, String)],
        body: Option<String>,
        cap: usize,
    ) -> Result<Reply, Fail>;
}

pub(super) struct Transport {
    client: rquest::Client,
    deadline: Instant,
}

/// Only the host, the scheme and the absence of credentials/ports are trusted.
fn admit(address: &str) -> Result<url::Url, Fail> {
    let rejected = || Fail("aistudio_http_destination_rejected");
    let url = url::Url::parse(address).map_err(|_| rejected())?;
    let host_ok = url.host_str().is_some_and(|h| HOSTS.contains(&h));
    if url.scheme() != "https"
        || !host_ok
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err(rejected());
    }
    Ok(url)
}

fn status_failure(status: u16) -> Fail {
    // Never place authentication headers or arbitrary upstream errors in logs/output.
    Fail(match status {
        403 => "aistudio_http_permission_denied",
        401 => "aistudio_http_login_required",
        _ => "aistudio_http_upstream_failed",
    })
}

static SHARED_CLIENT: std::sync::LazyLock<Option<rquest::Client>> =
    std::sync::LazyLock::new(|| {
        crate::http_client::builder()
            .emulation(rquest_util::Emulation::Firefox151)
            .redirect(rquest::redirect::Policy::none())
            .build()
            .ok()
    });

impl Transport {
    pub(super) fn new(timeout: Duration) -> Result<Self, Fail> {
        let timeout = timeout.clamp(Duration::from_secs(1), Duration::from_secs(180));
        // Firefox TLS/H2 emulation matches the Firefox user agent and the proof profile.
        let client = match SHARED_CLIENT.as_ref() {
            Some(client) => client.clone(),
            None => crate::http_client::builder()
                .emulation(rquest_util::Emulation::Firefox151)
                .redirect(rquest::redirect::Policy::none())
                .build()
                .map_err(|_| Fail("aistudio_http_worker_failed"))?,
        };
        Ok(Self {
            client,
            deadline: Instant::now() + timeout,
        })
    }
}

impl Exchange for Transport {
    fn remaining(&self) -> Result<Duration, Fail> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Fail("aistudio_http_deadline_exceeded"));
        }
        Ok(left)
    }

    async fn send(
        &self,
        stage: Stage,
        address: &str,
        headers: &[(&str, String)],
        body: Option<String>,
        cap: usize,
    ) -> Result<Reply, Fail> {
        let url = admit(address)?;
        let remaining = self.remaining()?;
        let method = if body.is_some() {
            rquest::Method::POST
        } else {
            rquest::Method::GET
        };
        let mut request = self
            .client
            .request(method, url.as_str())
            .default_headers(false)
            .timeout(remaining);
        for (name, value) in headers {
            request = request.header(*name, value.as_str());
        }
        if let Some(body) = body {
            request = request.body(body);
        }
        let response = request.send().await.map_err(|error| {
            Fail(if error.is_timeout() {
                "aistudio_http_deadline_exceeded"
            } else {
                "aistudio_http_request_failed"
            })
        })?;
        let status = response.status().as_u16();
        if stage == Stage::Bootstrap && (300..400).contains(&status) {
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok());
            let target = location.and_then(|l| url.join(l).ok());
            if target
                .is_some_and(|t| t.origin().ascii_serialization() == "https://accounts.google.com")
            {
                // Normal manual reauthentication only; never follow a sign-in/challenge redirect.
                return Err(Fail("aistudio_http_login_required"));
            }
        }
        let headers = response.headers().clone();
        let mut stream = response.bytes_stream();
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| {
                Fail(if error.is_timeout() {
                    "aistudio_http_deadline_exceeded"
                } else {
                    "aistudio_http_request_failed"
                })
            })?;
            if chunk.len() > cap - bytes.len() {
                return Err(Fail("aistudio_http_body_limit"));
            }
            bytes.extend_from_slice(&chunk);
        }
        if status != 200 {
            return Err(status_failure(status));
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        Ok(Reply { text, headers })
    }
}

#[cfg(test)]
pub(super) fn admit_for_test(address: &str) -> bool {
    admit(address).is_ok()
}
