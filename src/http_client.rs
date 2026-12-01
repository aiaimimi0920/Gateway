//! Gateway 默认 HTTP 构建入口；代理选择与客户端/TLS 配置分离。
mod native_claude;
mod native_codex;
pub(crate) mod native_cookie_sessions;
mod native_cookie_store;
mod proxy_policy;
pub mod proxy_settings;
pub(crate) mod public_addresses;
pub(crate) mod public_asset_url;
pub(crate) use native_claude::client as native_claude_client;
/// Bun's BoringSSL default ClientHello, shared by Bun-compiled CLIs (Claude Code, OpenCode).
pub(crate) use native_claude::options as bun_cli_tls_options;
pub(crate) use native_codex::client as native_codex_client;
pub(crate) use native_codex::send as send_native_codex;
pub(crate) use native_codex::websocket_client as native_codex_websocket_client;
pub(crate) use native_codex::websocket_tls as native_codex_websocket_tls;
pub(crate) use native_codex::FollowedRedirect;
pub(crate) use native_codex::NativeCodexConnection;
pub(crate) use proxy_policy::native::https_source as native_proxy_https_source;
pub(crate) use proxy_policy::native::matcher as native_proxy_matcher;

/// 保持旧环境/Windows 代理合同。显式代理调用者应先 `.no_proxy()` 再添加自己的代理。
pub fn builder() -> rquest::ClientBuilder {
    proxy_settings::rquest(rquest::Client::builder(), proxy_settings::active())
}

/// 与 Client::new 相同的构造失败策略，不改变调用者的 timeout/TLS 配置。
pub fn client() -> rquest::Client {
    builder()
        .build()
        .expect("failed to build default HTTP client")
}
