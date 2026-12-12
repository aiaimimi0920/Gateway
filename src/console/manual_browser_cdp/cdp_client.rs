//! Minimal loopback-only CDP WebSocket client for reading cookies from an owned import browser.
//!
//! Enforces strict loopback endpoint validation, `SystemInfo.getProcessInfo` PID ownership
//! verification, optional page-origin readiness polling, and bounded WebSocket frame sizes.

use super::CdpCookie;
#[path = "gemini_login.rs"]
mod gemini_login;
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::process::Child;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

const MAX_CDP_FRAME_BYTES: usize = 512 * 1024;
const MAX_PROFILE_COOKIES: usize = 1024;

#[derive(Deserialize)]
struct VersionResponse {
    #[serde(rename = "webSocketDebuggerUrl")]
    websocket_debugger_url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCdpCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
    expires: f64,
    secure: bool,
    #[serde(default)]
    http_only: bool,
    #[serde(default)]
    same_site: Option<String>,
    #[serde(default)]
    partition_key: Option<Value>,
    #[serde(default)]
    partition_key_opaque: bool,
}

type CdpStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn send_cdp_command(
    ws: &mut CdpStream,
    id: u64,
    method: &str,
    params: Value,
    timeout_budget: Duration,
) -> Result<Value, &'static str> {
    send_cdp_payload(
        ws,
        id,
        json!({
            "id": id,
            "method": method,
            "params": params,
        }),
        timeout_budget,
    )
    .await
}

async fn send_cdp_payload(
    ws: &mut CdpStream,
    id: u64,
    payload: Value,
    timeout_budget: Duration,
) -> Result<Value, &'static str> {
    let payload = payload.to_string();
    tokio::time::timeout(timeout_budget, async {
        ws.send(Message::Text(payload))
            .await
            .map_err(|_| "cdp_send_failed")?;
        loop {
            let Some(frame) = ws.next().await else {
                return Err("cdp_closed");
            };
            let text = match frame.map_err(|_| "cdp_read_failed")? {
                Message::Text(text) => text,
                Message::Ping(bytes) => {
                    let _ = ws.send(Message::Pong(bytes)).await;
                    continue;
                }
                Message::Close(_) => return Err("cdp_closed"),
                _ => continue,
            };
            if text.len() > MAX_CDP_FRAME_BYTES {
                return Err("cdp_frame_too_large");
            }
            let parsed: Value = serde_json::from_str(&text).map_err(|_| "cdp_json_invalid")?;
            if parsed.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if parsed.get("error").is_some() {
                return Err("cdp_command_error");
            }
            return Ok(parsed.get("result").cloned().unwrap_or(Value::Null));
        }
    })
    .await
    .map_err(|_| "cdp_timeout")?
}

fn validate_loopback_ws_url(raw: &str, expected_port: u16) -> Result<url::Url, &'static str> {
    let parsed = url::Url::parse(raw).map_err(|_| "cdp_ws_url_invalid")?;
    if parsed.scheme() != "ws"
        || parsed.host_str() != Some("127.0.0.1")
        || parsed.port() != Some(expected_port)
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !parsed.path().starts_with("/devtools/browser/")
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("cdp_ws_url_not_loopback");
    }
    Ok(parsed)
}

async fn discover_ws_url(port: u16, child: &mut Child) -> Result<url::Url, &'static str> {
    let http = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(1000))
        .build()
        .map_err(|_| "cdp_http_client_failed")?;
    let endpoint = format!("http://127.0.0.1:{port}/json/version");
    let deadline = Instant::now() + Duration::from_secs(15);

    while Instant::now() < deadline {
        if child
            .try_wait()
            .map_err(|_| "browser_wait_failed")?
            .is_some()
        {
            return Err("import_browser_exited_early");
        }
        if let Ok(resp) = http.get(&endpoint).send().await {
            if resp.status().is_success() {
                if let Ok(info) = resp.json::<VersionResponse>().await {
                    return validate_loopback_ws_url(&info.websocket_debugger_url, port);
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err("cdp_attach_timeout")
}

fn normalize_same_site(raw: Option<String>) -> Option<String> {
    raw.filter(|val| matches!(val.as_str(), "Strict" | "Lax" | "None"))
}

fn origin_matches(candidate_url: &str, expected_origin: &str) -> bool {
    let Ok(parsed) = url::Url::parse(candidate_url) else {
        return false;
    };
    parsed.origin().ascii_serialization() == expected_origin
}

pub(super) async fn read_owned_browser_cookies(
    port: u16,
    expected_pid: u32,
    wait_origin: Option<&str>,
    child: &mut Child,
) -> Result<Vec<CdpCookie>, &'static str> {
    let ws_url = discover_ws_url(port, child).await?;
    let mut ws_cfg = WebSocketConfig::default();
    ws_cfg.max_message_size = Some(MAX_CDP_FRAME_BYTES);
    ws_cfg.max_frame_size = Some(MAX_CDP_FRAME_BYTES);

    let (mut ws, _) = tokio::time::timeout(
        Duration::from_secs(5),
        tokio_tungstenite::connect_async_with_config(ws_url.as_str(), Some(ws_cfg), false),
    )
    .await
    .map_err(|_| "cdp_ws_connect_timeout")?
    .map_err(|_| "cdp_ws_connect_failed")?;

    let mut next_id = 1u64;
    let proc_info = send_cdp_command(
        &mut ws,
        next_id,
        "SystemInfo.getProcessInfo",
        json!({}),
        Duration::from_secs(3),
    )
    .await?;
    next_id += 1;

    let owns_browser = proc_info
        .get("processInfo")
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items.iter().any(|entry| {
                entry.get("type").and_then(Value::as_str) == Some("browser")
                    && entry.get("id").and_then(Value::as_u64) == Some(u64::from(expected_pid))
            })
        });
    if !owns_browser {
        let _ = ws.close(None).await;
        return Err("cdp_browser_ownership_mismatch");
    }

    let cookie_res = async {
        if wait_origin == Some("https://gemini.google.com") {
            gemini_login::verify(&mut ws, &mut next_id).await?;
        } else if let Some(origin) = wait_origin {
            let deadline = Instant::now() + Duration::from_secs(20);
            let mut found = None;
            while Instant::now() < deadline {
                let targets = send_cdp_command(
                    &mut ws,
                    next_id,
                    "Target.getTargets",
                    json!({}),
                    Duration::from_secs(3),
                )
                .await?;
                next_id += 1;
                found = targets
                    .get("targetInfos")
                    .and_then(Value::as_array)
                    .and_then(|list| {
                        list.iter()
                            .find(|item| {
                                item.get("type").and_then(Value::as_str) == Some("page")
                                    && item
                                        .get("url")
                                        .and_then(Value::as_str)
                                        .is_some_and(|u| origin_matches(u, origin))
                            })
                            .and_then(|item| item.get("targetId").and_then(Value::as_str))
                            .map(str::to_string)
                    });
                if found.is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(120)).await;
            }
            if found.is_none() {
                return Err("cdp_login_page_missing");
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }

        let cookie_res = send_cdp_command(
            &mut ws,
            next_id,
            "Storage.getCookies",
            json!({}),
            Duration::from_secs(5),
        )
        .await;
        cookie_res
    }
    .await;
    next_id += 1;

    let _ = send_cdp_command(
        &mut ws,
        next_id,
        "Browser.close",
        json!({}),
        Duration::from_secs(3),
    )
    .await;
    let _ = ws.close(None).await;
    let cookie_res = cookie_res?;

    let raw_list = cookie_res
        .get("cookies")
        .and_then(Value::as_array)
        .ok_or("cdp_cookies_missing")?;
    if raw_list.len() > MAX_PROFILE_COOKIES {
        return Err("cdp_cookie_limit");
    }

    let mut parsed = Vec::with_capacity(raw_list.len());
    for entry in raw_list {
        let raw: RawCdpCookie =
            serde_json::from_value(entry.clone()).map_err(|_| "cdp_cookie_invalid")?;
        parsed.push(CdpCookie {
            name: raw.name,
            value: raw.value,
            domain: raw.domain,
            path: raw.path,
            expires: raw.expires,
            secure: raw.secure,
            http_only: raw.http_only,
            same_site: normalize_same_site(raw.same_site),
            partitioned: raw.partition_key.is_some() || raw.partition_key_opaque,
        });
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_ws_url_rejects_foreign_hosts_and_ports() {
        assert!(validate_loopback_ws_url("ws://127.0.0.1:9222/devtools/browser/1", 9222).is_ok());
        assert!(validate_loopback_ws_url("ws://127.0.0.1:9223/devtools/browser/1", 9222).is_err());
        assert!(validate_loopback_ws_url("ws://localhost:9222/devtools/browser/1", 9222).is_err());
        assert!(validate_loopback_ws_url("wss://127.0.0.1:9222/devtools/browser/1", 9222).is_err());
        for url in [
            "ws://user@127.0.0.1:9222/devtools/browser/1",
            "ws://127.0.0.1:9222/devtools/browser/1?token=x",
            "ws://127.0.0.1:9222/devtools/browser/1#fragment",
            "ws://127.0.0.1:9222/devtools/page/1",
        ] {
            assert!(validate_loopback_ws_url(url, 9222).is_err());
        }
    }

    #[test]
    fn opaque_partition_is_not_an_unpartitioned_cookie() {
        let cookie: RawCdpCookie = serde_json::from_value(json!({
            "name":"fixture","value":"synthetic","domain":".google.com","path":"/",
            "expires":-1,"secure":true,"partitionKeyOpaque":true
        }))
        .unwrap();
        assert!(cookie.partition_key.is_some() || cookie.partition_key_opaque);
    }

    #[test]
    fn normalize_same_site_filters_non_standard_cdp_variants() {
        assert_eq!(
            normalize_same_site(Some("Lax".into())).as_deref(),
            Some("Lax")
        );
        assert_eq!(
            normalize_same_site(Some("Strict".into())).as_deref(),
            Some("Strict")
        );
        assert_eq!(
            normalize_same_site(Some("None".into())).as_deref(),
            Some("None")
        );
        assert_eq!(normalize_same_site(Some("Extended".into())), None);
        assert_eq!(normalize_same_site(None), None);
    }
}
