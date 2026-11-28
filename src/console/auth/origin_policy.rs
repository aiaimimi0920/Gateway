//! Block cross-origin browser requests from untrusted external websites while keeping
//! CLI/SDK callers, Tauri webviews, loopback, and private LAN consoles zero-friction.
use std::net::IpAddr;

use super::{forbidden_error, ConsoleAuthRuntime, ConsoleRequestContext};
use crate::error::GatewayError;

impl ConsoleAuthRuntime {
    pub(super) fn assert_browser_origin_allowed(
        &self,
        request: &ConsoleRequestContext,
    ) -> Result<(), GatewayError> {
        let origin = request.origin_key().trim();
        let lower = origin.to_ascii_lowercase();
        let Some(rest) = lower
            .strip_prefix("http://")
            .or_else(|| lower.strip_prefix("https://"))
        else {
            return Ok(());
        };
        let authority = rest.split('/').next().unwrap_or_default();
        let host = if authority.starts_with('[') {
            authority
                .split(']')
                .next()
                .map(|h| format!("{h}]"))
                .unwrap_or_default()
        } else {
            authority.split(':').next().unwrap_or_default().to_string()
        };
        if matches!(
            host.as_str(),
            "127.0.0.1" | "localhost" | "[::1]" | "tauri.localhost"
        ) || host.ends_with(".localhost")
            || self.remote_access_enabled
            || self
                .trusted_origins
                .iter()
                .chain(self.tauri_origins.iter())
                .any(|allowed| allowed.eq_ignore_ascii_case(origin))
        {
            return Ok(());
        }
        if let Ok(ip) = host.parse::<IpAddr>() {
            if ip.is_loopback() || is_private_lan_ip(ip) {
                return Ok(());
            }
        }
        Err(forbidden_error(
            "Cross-origin browser requests from untrusted external websites are not allowed on Gateway console endpoints",
            "console_origin_forbidden",
        ))
    }
}

fn is_private_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}
