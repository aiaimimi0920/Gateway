//! Classify the redirect without visiting it or exposing its URL or body.

use rquest::{header::LOCATION, Response};
use url::Url;

use crate::error::{FallbackHint, GatewayError};
use crate::protocol::gemini::web_reverse::{
    GEMINI_WEB_BROWSER_CHALLENGE_REQUIRED_CODE, GEMINI_WEB_SESSION_INVALID_CODE,
};

#[derive(Clone, Copy)]
pub(in crate::upstream) enum Redirect {
    Challenge,
    SignIn,
    Unexpected,
}

pub(in crate::upstream) fn classify(response: &Response) -> Option<Redirect> {
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let location = response
        .headers()
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Url::parse(value).ok())
        .filter(|url| {
            url.scheme() == "https"
                && url.port_or_known_default() == Some(443)
                && url.username().is_empty()
                && url.password().is_none()
        });
    Some(
        match location.as_ref().map(|url| (url.host_str(), url.path())) {
            Some((Some("www.google.com"), "/sorry/" | "/sorry/index")) => Redirect::Challenge,
            Some((Some("accounts.google.com"), path)) if is_sign_in_path(path) => Redirect::SignIn,
            _ => Redirect::Unexpected,
        },
    )
}

fn is_sign_in_path(path: &str) -> bool {
    matches!(path, "/ServiceLogin" | "/signin")
        || ["/signin/", "/v3/signin/", "/v2/signin/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
}

pub(super) fn reject(response: &Response, phase: &str) -> Result<(), GatewayError> {
    let Some(redirect) = classify(response) else {
        return Ok(());
    };
    let status = response.status().as_u16();
    let (code, reason) = match redirect {
        Redirect::Challenge => (
            GEMINI_WEB_BROWSER_CHALLENGE_REQUIRED_CODE,
            "Google redirected to its unusual-traffic verification page. Check normal Gemini access in your browser before retrying; this does not indicate an invalid account.",
        ),
        Redirect::SignIn => (
            GEMINI_WEB_SESSION_INVALID_CODE,
            "Google redirected to sign-in. Import a fresh session for this account.",
        ),
        Redirect::Unexpected => (
            "gemini_web_unexpected_redirect",
            "The upstream redirect was not followed.",
        ),
    };
    let message = format!("Gemini Web {phase} (HTTP {status}): {reason}");
    let mut error = if matches!(redirect, Redirect::SignIn) {
        GatewayError::unauthorized(message)
    } else {
        GatewayError::service_unavailable(message)
    }
    .with_provider(super::PROVIDER)
    .with_code(code);
    error.http_status = Some(status);
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: "Gemini Web upstream redirect requires operator review.".into(),
    };
    Err(error)
}
