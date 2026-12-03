//! Loopback OAuth2 callback query parser, fallback TCP listener, and completion HTML.
use super::{NAccountRuntime, PENDING_TTL_SECS};
use crate::error::GatewayError;
use std::{sync::Arc, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, PartialEq, Eq)]
pub enum CallbackOutcome {
    Authorized(String),
    ProviderError,
}

pub(super) fn callback_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/v1/naccount/callback")
}

pub fn parse_callback_query(
    query: &str,
    expected_state: &str,
    started_at: u64,
    now: u64,
) -> Result<CallbackOutcome, GatewayError> {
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
    let errors = values("error");
    if expected_state.is_empty()
        || states.len() != 1
        || states[0] != expected_state
        || now < started_at
        || now.saturating_sub(started_at) >= PENDING_TTL_SECS
    {
        return Err(
            GatewayError::bad_request("OAuth callback expired or invalid")
                .with_code("naccount_callback_invalid"),
        );
    }
    if !errors.is_empty() {
        if errors.len() != 1 || errors[0].is_empty() || !codes.is_empty() {
            return Err(
                GatewayError::bad_request("Conflicting OAuth callback parameters")
                    .with_code("naccount_callback_invalid"),
            );
        }
        return Ok(CallbackOutcome::ProviderError);
    }
    if codes.len() != 1 || codes[0].is_empty() || codes[0].len() > 4096 {
        return Err(
            GatewayError::bad_request("OAuth callback missing valid authorization code")
                .with_code("naccount_callback_invalid"),
        );
    }
    Ok(CallbackOutcome::Authorized(codes.remove(0)))
}

pub fn extract_callback_code(
    query: &str,
    expected_state: &str,
    started_at: u64,
    now: u64,
) -> Result<String, GatewayError> {
    match parse_callback_query(query, expected_state, started_at, now)? {
        CallbackOutcome::Authorized(code) => Ok(code),
        CallbackOutcome::ProviderError => Err(GatewayError::bad_request(
            "NAccount authorization was cancelled or denied",
        )
        .with_code("naccount_callback_invalid")),
    }
}

pub(super) async fn serve_fallback_callback(
    listener: tokio::net::TcpListener,
    runtime: Arc<NAccountRuntime>,
    state: Arc<crate::state::AppState>,
) {
    // Drain must release the listener even while another action owns `inner`.
    tokio::select! {
        biased;
        _ = runtime.callback_stop.wait() => {}
        _ = tokio::time::timeout(
            Duration::from_secs(PENDING_TTL_SECS),
            accept_callbacks(listener, &runtime, &state),
        ) => {}
    }
}

async fn accept_callbacks(
    listener: tokio::net::TcpListener,
    runtime: &NAccountRuntime,
    state: &crate::state::AppState,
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
            Some(query) => match runtime.finish_callback(state, query, true).await {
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
    use crate::naccount::{
        random_token, store::public_view, store::NAccountRecord, DEFAULT_CLIENT_ID, ISSUER,
        PRIMARY_CALLBACK_PORT,
    };

    #[test]
    fn pkce_url_and_callback_validation_reject_tampering_and_hide_verifier() {
        let state = random_token().unwrap();
        let verifier = random_token().unwrap();
        let record = NAccountRecord {
            issuer: ISSUER.into(),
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
        assert_eq!(auth.path(), "/login");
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
        assert_eq!(
            parse_callback_query(
                &format!("state={state}&error=access_denied"),
                &state,
                100,
                120
            )
            .unwrap(),
            CallbackOutcome::ProviderError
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
