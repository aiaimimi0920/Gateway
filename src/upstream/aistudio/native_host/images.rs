//! Credential-free public image checks. No browser state, redirects or proxy.
use crate::upstream::public_assets;
use futures::StreamExt;
use std::time::Duration;
use tokio::time::timeout;
use url::Url;

const LIMIT: usize = 4 << 20;
const TIMEOUT: Duration = Duration::from_secs(10);

fn target(raw: &str) -> Option<Url> {
    if raw.len() > 16384 || raw.contains('\\') || raw.bytes().any(|c| c.is_ascii_control()) {
        return None;
    }
    // URL parsers can erase explicit :443, empty userinfo or encoded host bytes.
    // Check the literal authority before interpreting any path or query.
    let host = raw
        .strip_prefix("https://")?
        .split(['/', '?', '#'])
        .next()?;
    if !matches!(
        host,
        "aistudio.google.com" | "www.google.com" | "www.gstatic.com" | "ssl.gstatic.com"
    ) {
        return None;
    }
    let url = public_assets::checked_url(raw).ok()?;
    (url.host_str() == Some(host)).then_some(url)
}

async fn probe(client: rquest::Client, url: Url) -> bool {
    let Ok(response) = client
        .get(url.as_str())
        .default_headers(false)
        .redirect(rquest::redirect::Policy::none())
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:152.0) Gecko/20100101 Firefox/152.0",
        )
        .header("Referer", "https://aistudio.google.com/")
        .send()
        .await
    else {
        return false;
    };
    if response.status().as_u16() != 200
        || !response
            .headers()
            .get("content-type")
            .is_some_and(|v| v.as_bytes().starts_with(b"image/"))
        || response
            .content_length()
            .is_some_and(|size| size > LIMIT as u64)
    {
        return false;
    }
    // Only the existence of the bytes matters, not their contents.
    let mut total = 0;
    let mut stream = response.bytes_stream();
    while let Some(next) = stream.next().await {
        let Ok(chunk) = next else { return false };
        if chunk.len() > LIMIT - total {
            return false;
        }
        total += chunk.len();
    }
    total != 0
}

/// Synchronous image check called from the engine thread. The async work owns
/// a parsed URL and runs on a private current-thread runtime.
pub(super) fn check(raw: &str) -> bool {
    if !(1..=16384).contains(&raw.len()) {
        return false;
    }
    let Some(url) = target(raw) else {
        return false;
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };
    let found = runtime.block_on(async {
        timeout(TIMEOUT, async {
            let Ok(client) = public_assets::client(&url, TIMEOUT).await else {
                return false;
            };
            probe(client, url).await
        })
        .await
        .unwrap_or(false)
    });
    // A resolver job may outlive its deadline. Don't block the caller on it.
    runtime.shutdown_background();
    found
}

#[cfg(test)]
mod tests;
