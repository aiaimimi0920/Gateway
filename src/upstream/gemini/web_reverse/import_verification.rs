//! Read-only connection check *after* the owned browser confirmed a signed-in account.
//! A failed connection is not a negative login signal. Never reuse cached app metadata.
use super::{bootstrap::app_body, redirect, session_cookies::SessionCookies};
use crate::protocol::gemini::web_reverse as surface;
use rquest::header::{HeaderMap, HeaderValue, ACCEPT, USER_AGENT};
use serde_json::Value;
use std::time::Duration;

const APP_URL: &str = "https://gemini.google.com/app";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ImportCheck {
    Verified,
    ClientUnavailable,
    Timeout,
    NetworkFailed,
    Challenge,
    UnexpectedRedirect,
    HttpStatus(u16),
    Incomplete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ImportRejection {
    InvalidMaterial,
    SignInRequired,
}

type CheckResult = Result<ImportCheck, ImportRejection>;

fn inspect_body(status: u16, content_type: Option<&str>, html: &str) -> CheckResult {
    if surface::response_indicates_browser_challenge(status, content_type, html) {
        return Ok(ImportCheck::Challenge);
    }
    if surface::response_indicates_session_invalid(status, content_type, html) {
        // A mere link to accounts.google.com (such as the account menu) is ambiguous.
        // Do not infer rejection from a generic upstream error code or echoed JSON.
        let lower = html.to_ascii_lowercase();
        if [
            "/servicelogin",
            "/signin",
            "sign in",
            "log in",
            "session expired",
            "unauthorized",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
        {
            return Err(ImportRejection::SignInRequired);
        }
        return Ok(ImportCheck::Incomplete);
    }
    if status != 200 {
        return Ok(ImportCheck::HttpStatus(status));
    }
    let Ok(bootstrap) = surface::parse_bootstrap_from_app_html(html, None) else {
        return Ok(ImportCheck::Incomplete);
    };
    let valid = |value: &Option<String>| {
        value
            .as_ref()
            .is_some_and(|s| !s.is_empty() && s.len() <= 2048)
    };
    // Canvas's signed Cookie route permits a missing SNlM0e; both require real app metadata.
    if !valid(&bootstrap.build_label) || !valid(&bootstrap.session_id) {
        return Ok(ImportCheck::Incomplete);
    }
    Ok(ImportCheck::Verified)
}

async fn inspect_response(response: rquest::Result<rquest::Response>) -> CheckResult {
    let response = match response {
        Ok(response) => response,
        Err(e) if e.is_timeout() => return Ok(ImportCheck::Timeout),
        Err(_) => return Ok(ImportCheck::NetworkFailed),
    };
    if let Some(target) = redirect::classify(&response) {
        return match target {
            redirect::Redirect::SignIn => Err(ImportRejection::SignInRequired),
            redirect::Redirect::Challenge => Ok(ImportCheck::Challenge),
            redirect::Redirect::Unexpected => Ok(ImportCheck::UnexpectedRedirect),
        };
    }
    // Use the actual HTTP status before reading a possibly broken body. An incomplete
    // bootstrap used to be represented by a synthetic 401 and must not reach this branch.
    let status = response.status().as_u16();
    if status == 401 {
        return Err(ImportRejection::SignInRequired);
    }
    let content_type = response
        .headers()
        .get(rquest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    match app_body(response).await {
        Ok(html) => inspect_body(status, content_type.as_deref(), &html),
        Err(e) if e.kind == crate::error::ErrorKind::Timeout => Ok(ImportCheck::Timeout),
        Err(e) if e.code.as_deref() == Some("gemini_web_bootstrap_body_invalid") => {
            Ok(ImportCheck::Incomplete)
        }
        Err(_) => Ok(ImportCheck::NetworkFailed),
    }
}

pub(crate) async fn verify_import_cookies(state: &Value) -> CheckResult {
    let cookies = SessionCookies::from_storage_state(APP_URL, state)
        .map_err(|_| ImportRejection::InvalidMaterial)?;
    let mut headers = HeaderMap::new();
    cookies
        .apply(APP_URL, &mut headers)
        .map_err(|_| ImportRejection::InvalidMaterial)?;
    if !headers.contains_key(rquest::header::COOKIE) {
        return Err(ImportRejection::InvalidMaterial);
    }
    headers.insert(ACCEPT, HeaderValue::from_static("text/html"));
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static(surface::GEMINI_WEB_DEFAULT_USER_AGENT),
    );
    let Ok(client) = crate::http_client::builder()
        .redirect(rquest::redirect::Policy::none())
        .timeout(Duration::from_secs(6))
        .build()
    else {
        return Ok(ImportCheck::ClientUnavailable);
    };
    // One fixed official GET, no prompt, RPC, follow-up, retry or cross-provider fallback.
    inspect_response(client.get(APP_URL).headers(headers).send().await).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_live_bootstrap_reports_http_verification() {
        for html in [
            "",
            "<html><a href='https://accounts.google.com/SignOutOptions'>Account</a></html>",
            r#"{"cfb2h":"build"}"#,
            r#"{"FdrFJe":"session"}"#,
            r#"{"cfb2h":"","FdrFJe":"session"}"#,
        ] {
            assert_eq!(
                inspect_body(200, Some("text/html"), html),
                Ok(ImportCheck::Incomplete)
            );
        }
        let html = r#"{"cfb2h":"build","FdrFJe":"session"}"#;
        assert_eq!(
            inspect_body(200, Some("text/html"), html),
            Ok(ImportCheck::Verified)
        );
        for status in [403, 429, 500] {
            assert_eq!(
                inspect_body(status, Some("text/html"), html),
                Ok(ImportCheck::HttpStatus(status))
            );
        }
        assert_eq!(
            inspect_body(
                200,
                Some("text/html"),
                &format!(r#"{{"cfb2h":"{}","FdrFJe":"session"}}"#, "x".repeat(2049))
            ),
            Ok(ImportCheck::Incomplete)
        );
    }

    #[tokio::test]
    async fn challenge_and_transport_issues_are_not_login_rejections() {
        for (status, location, body, expected) in [
            (
                302,
                "https://accounts.google.com/ServiceLogin",
                "",
                Err(ImportRejection::SignInRequired),
            ),
            (
                303,
                "https://accounts.google.com/v3/signin/identifier",
                "",
                Err(ImportRejection::SignInRequired),
            ),
            (401, "", "", Err(ImportRejection::SignInRequired)),
            (
                200,
                "",
                "<html>Sign in</html>",
                Err(ImportRejection::SignInRequired),
            ),
            (
                403,
                "",
                "<html>Session expired</html>",
                Err(ImportRejection::SignInRequired),
            ),
            (
                302,
                "https://www.google.com/sorry/index?private=1",
                "",
                Ok(ImportCheck::Challenge),
            ),
            (
                302,
                "https://accounts.google.com.invalid/signin",
                "",
                Ok(ImportCheck::UnexpectedRedirect),
            ),
            (
                403,
                "",
                "<html>Unusual traffic. Sign in</html>",
                Ok(ImportCheck::Challenge),
            ),
            (
                503,
                "",
                r#"{"code":"gemini_web_session_invalid"}"#,
                Ok(ImportCheck::HttpStatus(503)),
            ),
        ] {
            let response = axum::http::Response::builder()
                .status(status)
                .header("location", location)
                .header("content-type", "text/html")
                .body(body)
                .unwrap();
            assert_eq!(
                inspect_response(Ok(rquest::Response::from(response))).await,
                expected
            );
        }
        let bad = serde_json::json!({"cookies":[]});
        assert_eq!(
            verify_import_cookies(&bad).await,
            Err(ImportRejection::InvalidMaterial)
        );
    }

    #[tokio::test]
    async fn dropped_loopback_response_reports_network_failure_without_a_retry() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/app", listener.local_addr().unwrap());
        let client = rquest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let (response, ()) = tokio::join!(client.get(url).send(), async move {
            drop(listener.accept().await.unwrap());
        });
        assert_eq!(
            inspect_response(response).await,
            Ok(ImportCheck::NetworkFailed)
        );
    }
}
