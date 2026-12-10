#[path = "client_debug.rs"]
mod debug;

use super::{Duration, Emulation, PgPool, RedisPool, RequestTimeBrowserPolicy, UpstreamClient};
use rquest::IntoEmulation;
use std::sync::{Arc, OnceLock};

/// Lazily initializes specialized TLS/HTTP client pools on first route hit so idle
/// startups do not allocate duplicate certificate stores or HTTP/2 keepalive loops.
pub struct LazyClient<C> {
    cell: Arc<OnceLock<C>>,
    init: fn(Duration) -> C,
    timeout: Duration,
}

impl<C> LazyClient<C> {
    pub(crate) fn new(timeout: Duration, init: fn(Duration) -> C) -> Self {
        Self {
            cell: Arc::new(OnceLock::new()),
            init,
            timeout,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_initialized(&self) -> bool {
        self.cell.get().is_some()
    }
}

impl<C> Clone for LazyClient<C> {
    fn clone(&self) -> Self {
        Self {
            cell: Arc::clone(&self.cell),
            init: self.init,
            timeout: self.timeout,
        }
    }
}

impl<C> std::ops::Deref for LazyClient<C> {
    type Target = C;

    fn deref(&self) -> &Self::Target {
        self.cell.get_or_init(|| (self.init)(self.timeout))
    }
}

impl<C> std::borrow::Borrow<C> for LazyClient<C> {
    fn borrow(&self) -> &C {
        self
    }
}

impl<C> From<C> for LazyClient<C> {
    fn from(value: C) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(value);
        Self {
            cell: Arc::new(cell),
            init: |_| unreachable!("pre-initialized LazyClient"),
            timeout: Duration::ZERO,
        }
    }
}

fn build_plain_http(timeout: Duration) -> rquest::Client {
    let connect_timeout = timeout.min(Duration::from_secs(15));
    let plain_h2 = rquest::http2::Http2Options::builder()
        .keep_alive_interval(Duration::from_secs(15))
        .keep_alive_timeout(Duration::from_secs(10))
        .keep_alive_while_idle(true)
        .build();
    let plain_http = crate::http_client::builder()
        .http2_options(plain_h2)
        .tcp_nodelay(true)
        .tcp_keepalive(Duration::from_secs(15))
        .pool_idle_timeout(Duration::from_secs(25))
        .connect_timeout(connect_timeout)
        .read_timeout(timeout)
        .build()
        .expect("failed to build plain rquest client");
    plain_http
}

fn build_lobsterai_http(timeout: Duration) -> rquest::Client {
    let connect_timeout = timeout.min(Duration::from_secs(15));
    let plain_h2 = rquest::http2::Http2Options::builder()
        .keep_alive_interval(Duration::from_secs(15))
        .keep_alive_timeout(Duration::from_secs(10))
        .keep_alive_while_idle(true)
        .build();
    crate::http_client::builder()
        .http2_options(plain_h2)
        .tcp_nodelay(true)
        .tcp_keepalive(Duration::from_secs(15))
        .pool_idle_timeout(Duration::from_secs(25))
        .connect_timeout(connect_timeout)
        .retry(rquest::retry::Policy::never())
        .build()
        .expect("failed to build LobsterAI client")
}

impl UpstreamClient {
    /// Create a new client with the given request timeout.
    ///
    /// Uses the configured Chrome TLS profile through wreq's BoringSSL backend.
    /// This alone does not establish complete JA3/JA4 identity or provider acceptance.
    pub fn new(timeout_secs: u64) -> Self {
        Self::new_with_runtime(timeout_secs, None, None)
    }

    pub fn new_with_runtime(
        timeout_secs: u64,
        redis_pool: Option<RedisPool>,
        pg_pool: Option<PgPool>,
    ) -> Self {
        let timeout = Duration::from_secs(timeout_secs);
        let connect_timeout = timeout.min(Duration::from_secs(15));
        // Mutate Chrome136's existing Http2Options in-place so its TLS ClientHello,
        // HTTP/2 SETTINGS order, pseudo-header order and window sizes stay intact.
        let mut chrome = Emulation::Chrome136.into_emulation();
        if let Some(ref mut h2) = chrome.http2_options {
            h2.keep_alive_interval = Some(Duration::from_secs(15));
            h2.keep_alive_timeout = Duration::from_secs(10);
            h2.keep_alive_while_idle = true;
        }
        let http = crate::http_client::builder()
            .emulation(chrome)
            .tcp_nodelay(true)
            .tcp_keepalive(Duration::from_secs(15))
            .pool_idle_timeout(Duration::from_secs(25))
            .connect_timeout(connect_timeout)
            .read_timeout(timeout)
            .build()
            .expect("failed to build rquest client");
        let browser_executor_base_url = std::env::var("GATEWAY_BROWSER_EXECUTOR_BASE_URL")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty());
        let browser_executor_bearer_token = std::env::var("GATEWAY_BROWSER_EXECUTOR_BEARER_TOKEN")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let request_time_browser_policy = RequestTimeBrowserPolicy::from_env();

        Self {
            cloudflare_neurons: Default::default(),
            luma_web_sessions: Default::default(),
            lobsterai_http: LazyClient::new(timeout, build_lobsterai_http),
            fallback_native_http: Default::default(),
            wait_http: Default::default(),
            sensenova_fixture_http: None,
            commandcode_fixture_http: None,
            http,
            plain_http: LazyClient::new(timeout, build_plain_http),
            native_claude_http: LazyClient::new(timeout, crate::http_client::native_claude_client),
            native_http: LazyClient::new(timeout, crate::http_client::native_codex_client),
            native_sessions: Default::default(),
            freebuff: std::sync::Arc::new(crate::protocol::freebuff::RunRuntime::default()),
            dots: Default::default(),
            sap_aicore: std::sync::Arc::new(
                crate::protocol::sap_aicore::auth::TokenCache::default(),
            ),
            timeout,
            browser_executor_base_url,
            browser_executor_bearer_token,
            request_time_browser_policy,
            redis_pool,
            pg_pool,
        }
    }
}
