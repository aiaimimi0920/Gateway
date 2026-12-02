//! Unified NAccount OAuth2 PKCE session for Gateway Console (`Gateway Desktop` client).
#[cfg(test)]
mod callback_tests;
mod store;
mod transport;

use crate::{console::ConsoleConfig, error::GatewayError, local_runtime::LocalRuntime};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use store::{
    apply_tokens_and_profile, load_sealed_disk, public_view, save_sealed_disk, NAccountRecord,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Mutex,
    task::JoinHandle,
};

pub const ISSUER: &str = "https://naccount-auth.aiaimimi.com";
pub const ACCOUNT_CENTER_URL: &str = "https://naccount-auth.aiaimimi.com/account";
pub const DEFAULT_CLIENT_ID: &str =
    "70a97d9c068bA2C9073128f9DDfd525e5B13A58a84B08A3d95ed8A8bd492d405";
pub const PRIMARY_CALLBACK_PORT: u16 = 4200;
pub const FALLBACK_CALLBACK_PORT: u16 = 14285;
const PENDING_TTL_SECS: u64 = 600;

#[derive(Debug, Default)]
pub struct NAccountRuntime {
    inner: Mutex<RuntimeInner>,
    issuer_override: parking_lot::RwLock<Option<String>>,
}

#[derive(Debug, Default)]
struct RuntimeInner {
    hydrated: bool,
    current: Option<NAccountRecord>,
    fallback_listener: Option<JoinHandle<()>>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn random_token() -> Result<String, GatewayError> {
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| GatewayError::server_error("System RNG unavailable"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub(super) fn configured_client_id() -> Result<String, GatewayError> {
    let value = std::env::var("GATEWAY_NACCOUNT_CLIENT_ID")
        .ok()
        .map(|raw| raw.trim().to_owned())
        .filter(|raw| !raw.is_empty())
        .unwrap_or_else(|| DEFAULT_CLIENT_ID.to_owned());
    if value.len() > 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(
            GatewayError::service_unavailable("Invalid GATEWAY_NACCOUNT_CLIENT_ID")
                .with_code("naccount_not_configured"),
        );
    }
    Ok(value)
}

fn callback_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/v1/naccount/callback")
}

pub fn extract_callback_code(
    query: &str,
    expected_state: &str,
    started_at: u64,
    now: u64,
) -> Result<String, GatewayError> {
    let parsed = reqwest::Url::parse(&format!("http://127.0.0.1/v1/naccount/callback?{query}"))
        .map_err(|_| {
            GatewayError::bad_request("Invalid OAuth callback query")
                .with_code("naccount_callback_invalid")
        })?;
    let pairs: Vec<(String, String)> = parsed.query_pairs().into_owned().collect();
    let values = |key: &str| -> Vec<String> {
        pairs
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .collect()
    };
    let states = values("state");
    let mut codes = values("code");
    if !values("error").is_empty()
        || expected_state.is_empty()
        || states.len() != 1
        || codes.len() != 1
        || states[0] != expected_state
        || codes[0].is_empty()
        || codes[0].len() > 4096
        || now < started_at
        || now.saturating_sub(started_at) >= PENDING_TTL_SECS
    {
        return Err(
            GatewayError::bad_request("OAuth callback expired or invalid")
                .with_code("naccount_callback_invalid"),
        );
    }
    Ok(codes.remove(0))
}

impl NAccountRuntime {
    fn issuer(&self) -> String {
        self.issuer_override
            .read()
            .clone()
            .unwrap_or_else(|| ISSUER.to_owned())
    }

    #[allow(dead_code)]
    #[cfg(test)]
    pub(crate) fn set_test_issuer(&self, issuer: String) {
        *self.issuer_override.write() = Some(issuer);
    }

    pub fn close(&self) {
        if let Ok(mut guard) = self.inner.try_lock() {
            if let Some(handle) = guard.fallback_listener.take() {
                handle.abort();
            }
        }
    }

    fn ensure_hydrated(
        inner: &mut RuntimeInner,
        config: &ConsoleConfig,
        local: Option<&LocalRuntime>,
    ) {
        if !inner.hydrated {
            inner.current = load_sealed_disk(config, local);
            inner.hydrated = true;
        }
        if inner.current.as_ref().is_some_and(|rec| {
            rec.access_token.is_empty()
                && now_secs().saturating_sub(rec.started_at) >= PENDING_TTL_SECS
        }) {
            inner.current = None;
            if let Some(handle) = inner.fallback_listener.take() {
                handle.abort();
            }
        }
    }

    pub async fn handle_action(
        self: &Arc<Self>,
        state: &Arc<crate::state::AppState>,
        action: &str,
    ) -> Result<Value, GatewayError> {
        let issuer = self.issuer();
        let mut inner = self.inner.lock().await;
        Self::ensure_hydrated(
            &mut inner,
            &state.config.console,
            state.local_runtime.as_ref(),
        );
        match action {
            "status" => Ok(public_view(&issuer, inner.current.as_ref())),
            "start" => {
                if inner
                    .current
                    .as_ref()
                    .is_some_and(|rec| !rec.access_token.is_empty())
                {
                    return Err(GatewayError::conflict(
                        "Sign out before starting a new NAccount login",
                    )
                    .with_code("naccount_logout_required"));
                }
                if let Some(handle) = inner.fallback_listener.take() {
                    handle.abort();
                }
                let redirect_uri = if state.config.port == PRIMARY_CALLBACK_PORT {
                    callback_uri(PRIMARY_CALLBACK_PORT)
                } else {
                    let listener =
                        tokio::net::TcpListener::bind(("127.0.0.1", FALLBACK_CALLBACK_PORT))
                            .await
                            .map_err(|_| {
                                GatewayError::conflict(
                            "Fallback NAccount callback port 127.0.0.1:14285 is unavailable",
                        )
                        .with_code("naccount_callback_port_required")
                            })?;
                    let runtime = Arc::clone(self);
                    let app_state = Arc::clone(state);
                    inner.fallback_listener = Some(tokio::spawn(async move {
                        let _ = tokio::time::timeout(
                            Duration::from_secs(PENDING_TTL_SECS),
                            serve_fallback_callback(listener, runtime, app_state),
                        )
                        .await;
                    }));
                    callback_uri(FALLBACK_CALLBACK_PORT)
                };
                let record = NAccountRecord {
                    client_id: configured_client_id()?,
                    redirect_uri,
                    state: random_token()?,
                    verifier: random_token()?,
                    started_at: now_secs(),
                    ..Default::default()
                };
                let response = public_view(&issuer, Some(&record));
                inner.current = Some(record);
                Ok(response)
            }
            "refresh" => {
                let Some(mut record) = inner.current.clone() else {
                    return Ok(public_view(&issuer, None));
                };
                if record.access_token.is_empty() {
                    return Ok(public_view(&issuer, Some(&record)));
                }
                if record.refresh_token.is_empty() {
                    inner.current = None;
                    save_sealed_disk(&state.config.console, state.local_runtime.as_ref(), None);
                    return Ok(public_view(&issuer, None));
                }
                let token_res = transport::exchange_token(
                    &issuer,
                    &[
                        ("grant_type", "refresh_token"),
                        ("client_id", record.client_id.as_str()),
                        ("refresh_token", record.refresh_token.as_str()),
                    ],
                )
                .await;
                let token = match token_res {
                    Ok(val) => val,
                    Err(err) if err.http_status == Some(401) => {
                        inner.current = None;
                        save_sealed_disk(&state.config.console, state.local_runtime.as_ref(), None);
                        return Ok(public_view(&issuer, None));
                    }
                    Err(_) => return Ok(public_view(&issuer, Some(&record))),
                };
                let access = token["access_token"].as_str().unwrap_or_default();
                let profile = match transport::fetch_profile(&issuer, access).await {
                    Ok(val) => val,
                    Err(err) if err.http_status == Some(401) => {
                        inner.current = None;
                        save_sealed_disk(&state.config.console, state.local_runtime.as_ref(), None);
                        return Ok(public_view(&issuer, None));
                    }
                    Err(err) => return Err(err),
                };
                apply_tokens_and_profile(&mut record, &token, &profile)?;
                save_sealed_disk(
                    &state.config.console,
                    state.local_runtime.as_ref(),
                    Some(&record),
                );
                let out = public_view(&issuer, Some(&record));
                inner.current = Some(record);
                Ok(out)
            }
            "logout" => {
                if let Some(handle) = inner.fallback_listener.take() {
                    handle.abort();
                }
                let prev = inner.current.take();
                save_sealed_disk(&state.config.console, state.local_runtime.as_ref(), None);
                let revoked = match prev {
                    Some(rec) if !rec.refresh_token.is_empty() => {
                        transport::revoke_refresh_token(&issuer, &rec.client_id, &rec.refresh_token)
                            .await
                    }
                    _ => true,
                };
                Ok(json!({
                    "status": "signed_out",
                    "configured": configured_client_id().is_ok(),
                    "remoteRevoked": revoked,
                    "accountCenterUrl": ACCOUNT_CENTER_URL,
                }))
            }
            _ => Err(GatewayError::not_found("Unknown NAccount action")
                .with_code("naccount_route_unknown")),
        }
    }

    pub async fn complete_callback(
        &self,
        state: &crate::state::AppState,
        raw_query: &str,
    ) -> Result<(), GatewayError> {
        self.finish_callback(state, raw_query, false).await
    }

    async fn finish_callback(
        &self,
        state: &crate::state::AppState,
        raw_query: &str,
        from_listener: bool,
    ) -> Result<(), GatewayError> {
        let issuer = self.issuer();
        let mut inner = self.inner.lock().await;
        Self::ensure_hydrated(
            &mut inner,
            &state.config.console,
            state.local_runtime.as_ref(),
        );
        let Some(pending) = inner.current.as_ref() else {
            return Err(GatewayError::bad_request("No pending NAccount login")
                .with_code("naccount_callback_invalid"));
        };
        if !pending.access_token.is_empty() {
            return Err(GatewayError::conflict("NAccount is already signed in")
                .with_code("naccount_callback_invalid"));
        }
        let code =
            extract_callback_code(raw_query, &pending.state, pending.started_at, now_secs())?;
        let mut pending = inner.current.take().expect("pending validated under lock");
        if let Some(handle) = inner.fallback_listener.take() {
            // The alternate listener must finish its exchange and HTTP response.
            if !from_listener {
                handle.abort();
            }
        }
        let token = transport::exchange_token(
            &issuer,
            &[
                ("grant_type", "authorization_code"),
                ("client_id", pending.client_id.as_str()),
                ("code", code.as_str()),
                ("redirect_uri", pending.redirect_uri.as_str()),
                ("code_verifier", pending.verifier.as_str()),
            ],
        )
        .await?;
        let access = token["access_token"].as_str().unwrap_or_default();
        let profile = transport::fetch_profile(&issuer, access).await?;
        apply_tokens_and_profile(&mut pending, &token, &profile)?;
        save_sealed_disk(
            &state.config.console,
            state.local_runtime.as_ref(),
            Some(&pending),
        );
        inner.current = Some(pending);
        Ok(())
    }
}

async fn serve_fallback_callback(
    listener: tokio::net::TcpListener,
    runtime: Arc<NAccountRuntime>,
    state: Arc<crate::state::AppState>,
) {
    loop {
        let Ok((mut stream, peer)) = listener.accept().await else {
            return;
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let mut buf = [0u8; 8192];
        let Ok(Ok(read)) = tokio::time::timeout(Duration::from_secs(5), async {
            let mut n = 0;
            while n < buf.len() && !buf[..n].contains(&b'\n') {
                let count = stream.read(&mut buf[n..]).await?;
                if count == 0 {
                    break;
                }
                n += count;
            }
            Ok::<_, std::io::Error>(n)
        })
        .await
        else {
            continue;
        };
        let head = String::from_utf8_lossy(&buf[..read]);
        let target = head
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("GET "))
            .and_then(|rest| rest.split_whitespace().next())
            .unwrap_or("");
        let (ok, finished) = match target.strip_prefix("/v1/naccount/callback?") {
            Some(query) => match runtime.finish_callback(&state, query, true).await {
                Ok(()) => (true, true),
                Err(error) => (
                    false,
                    error.code.as_deref() != Some("naccount_callback_invalid"),
                ),
            },
            None => (false, false),
        };
        let (status_line, html) = callback_html(ok);
        let response = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.shutdown().await;
        if finished {
            return;
        }
    }
}

pub fn callback_html(ok: bool) -> (&'static str, &'static str) {
    if ok {
        (
            "200 OK",
            "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>NAccount · Gateway</title><style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#090c11;color:#f7f8ef;font:14px/1.6 system-ui,sans-serif}.card{padding:24px 32px;border:1px solid rgba(247,248,239,.12);border-radius:8px;background:#0e1218;text-align:center}strong{display:block;font-size:16px;margin-bottom:6px;color:#d9ff38}span{color:#929a9f;font-size:13px}</style></head><body><div class=\"card\"><strong>登录成功</strong><span>已同步至 Gateway 客户端，现在可以关闭此页面。</span></div></body></html>",
        )
    } else {
        (
            "400 Bad Request",
            "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>NAccount · Gateway</title><style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#090c11;color:#f7f8ef;font:14px/1.6 system-ui,sans-serif}.card{padding:24px 32px;border:1px solid rgba(244,63,94,.35);border-radius:8px;background:#0e1218;text-align:center}strong{display:block;font-size:16px;margin-bottom:6px;color:#f43f5e}span{color:#929a9f;font-size:13px}</style></head><body><div class=\"card\"><strong>登录回调已过期或无效</strong><span>请返回 Gateway 客户端重新点击「登录 / 注册」。</span></div></body></html>",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_url_and_callback_validation_reject_tampering_and_hide_verifier() {
        let state = random_token().unwrap();
        let verifier = random_token().unwrap();
        let record = NAccountRecord {
            client_id: DEFAULT_CLIENT_ID.into(),
            redirect_uri: callback_uri(PRIMARY_CALLBACK_PORT),
            state: state.clone(),
            verifier: verifier.clone(),
            started_at: 100,
            ..Default::default()
        };
        let view = public_view(ISSUER, Some(&record));
        let serialized = view.to_string();
        assert!(!serialized.contains(&verifier));
        let auth = reqwest::Url::parse(view["authorizationUrl"].as_str().unwrap()).unwrap();
        assert_eq!(auth.origin().ascii_serialization(), ISSUER);
        assert!(
            auth.query_pairs()
                .any(|(k, v)| k == "redirect_uri"
                    && v == "http://127.0.0.1:4200/v1/naccount/callback")
        );

        let ok_query = format!("state={state}&code=auth-code-1");
        assert_eq!(
            extract_callback_code(&ok_query, &state, 100, 120).unwrap(),
            "auth-code-1"
        );
        assert!(extract_callback_code(&ok_query, &state, 100, 700).is_err());
        assert!(extract_callback_code(&format!("{ok_query}&code=dup"), &state, 100, 120).is_err());
        assert!(extract_callback_code("state=wrong&code=auth-code-1", &state, 100, 120).is_err());
        assert!(extract_callback_code(
            &format!("{ok_query}&error=access_denied"),
            &state,
            100,
            120
        )
        .is_err());
    }
}
