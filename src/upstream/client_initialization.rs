#[path = "client_debug.rs"]
mod debug;

use super::{Duration, Emulation, PgPool, RedisPool, RequestTimeBrowserPolicy, UpstreamClient};
use rquest::IntoEmulation;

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
        let plain_h2 = rquest::http2::Http2Options::builder()
            .keep_alive_interval(Duration::from_secs(15))
            .keep_alive_timeout(Duration::from_secs(10))
            .keep_alive_while_idle(true)
            .build();
        let http = crate::http_client::builder()
            .emulation(chrome)
            .tcp_nodelay(true)
            .tcp_keepalive(Duration::from_secs(15))
            .pool_idle_timeout(Duration::from_secs(25))
            .connect_timeout(connect_timeout)
            .read_timeout(timeout)
            .build()
            .expect("failed to build rquest client");
        let plain_http = crate::http_client::builder()
            .http2_options(plain_h2.clone())
            .tcp_nodelay(true)
            .tcp_keepalive(Duration::from_secs(15))
            .pool_idle_timeout(Duration::from_secs(25))
            .connect_timeout(connect_timeout)
            .read_timeout(timeout)
            .build()
            .expect("failed to build plain rquest client");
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
            lobsterai_http: crate::http_client::builder()
                .http2_options(plain_h2)
                .tcp_nodelay(true)
                .tcp_keepalive(Duration::from_secs(15))
                .pool_idle_timeout(Duration::from_secs(25))
                .connect_timeout(connect_timeout)
                .retry(rquest::retry::Policy::never())
                .build()
                .expect("failed to build LobsterAI client"),
            fallback_native_http: Default::default(),
            wait_http: Default::default(),
            sensenova_fixture_http: None,
            commandcode_fixture_http: None,
            http,
            plain_http,
            native_claude_http: crate::http_client::native_claude_client(timeout),
            native_http: crate::http_client::native_codex_client(timeout),
            native_sessions: Default::default(),
            freebuff: std::sync::Arc::new(crate::protocol::freebuff::RunRuntime::default()),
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
