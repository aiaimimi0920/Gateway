//! One request owns loaded state; commits never alter an accepted result or replay business I/O.
use super::{http_checkpoint::Checkpoint, session_cookies::SessionCookies};
use crate::{
    error::{ErrorKind, GatewayError},
    object_storage::gateway_object_storage,
    protocol::gemini::{
        shared::GEMINI_WEB_COOKIE_OBJECT_PREFIX, web_reverse::GEMINI_WEB_SESSION_INVALID_CODE,
    },
    routing::candidate::ProviderAccountPayload,
};
use rquest::header::{HeaderMap, COOKIE};
use std::ops::{Deref, DerefMut};

pub(super) struct HttpSession {
    cookies: SessionCookies,
    checkpoint: Option<Checkpoint>,
}

impl std::fmt::Debug for HttpSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HttpSession([redacted])")
    }
}

impl HttpSession {
    pub(super) async fn start(
        base: &str,
        payload: &ProviderAccountPayload,
        headers: &HeaderMap,
    ) -> Result<Self, GatewayError> {
        let object_key = payload
            .runtime_state_object_key
            .as_deref()
            .filter(|key| key.starts_with(GEMINI_WEB_COOKIE_OBJECT_PREFIX));
        let mut cookies = match object_key {
            Some(key) => load_imported(base, key).await?,
            None => SessionCookies::new(base, headers)?,
        };
        let checkpoint = match Checkpoint::load(base, payload, headers).await? {
            None => None,
            Some((checkpoint, state)) => {
                if let Some(state) = state {
                    cookies = SessionCookies::restore(base, state)?;
                }
                Some(checkpoint)
            }
        };
        if object_key.is_some() {
            require_primary(&cookies, base)?;
        }
        Ok(Self {
            cookies,
            checkpoint,
        })
    }

    pub(super) async fn commit(&mut self) {
        let Some(checkpoint) = self.checkpoint.as_mut() else {
            return;
        };
        if let Err(error) = checkpoint.save(Some(self.cookies.snapshot())).await {
            // Never log filesystem, SQL, codec details or the session itself.
            tracing::warn!(
                code = error
                    .code
                    .as_deref()
                    .unwrap_or("gemini_web_http_auth_checkpoint_failed"),
                "Gemini HTTP auth checkpoint not committed"
            );
        }
    }

    pub(super) async fn invalidate(&mut self, error: &GatewayError) {
        if error.kind != ErrorKind::Authentication {
            return;
        }
        let Some(checkpoint) = self.checkpoint.as_mut() else {
            return;
        };
        if let Err(error) = checkpoint.save(None).await {
            tracing::warn!(
                code = error
                    .code
                    .as_deref()
                    .unwrap_or("gemini_web_http_auth_checkpoint_failed"),
                "Gemini HTTP auth invalidation not committed"
            );
        }
    }
}

async fn load_imported(base: &str, key: &str) -> Result<SessionCookies, GatewayError> {
    let invalid = || {
        GatewayError::service_unavailable(
        "Gemini Web could not read its scoped Cookie bundle. Check storage or import the session again.",
    ).with_provider(super::PROVIDER)
     .with_code("gemini_web_cookie_bundle_unavailable")
    };
    let url = url::Url::parse(base).map_err(|_| invalid())?;
    if url.origin().ascii_serialization() != "https://gemini.google.com"
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid());
    }
    let bytes = gateway_object_storage()
        .map_err(|_| invalid())?
        .read_bytes_with_limit(key, 32 * 1024)
        .await
        .map_err(|_| invalid())?;
    let state = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    SessionCookies::from_storage_state(base, &state).map_err(|_| invalid())
}

fn require_primary(cookies: &SessionCookies, target: &str) -> Result<(), GatewayError> {
    let mut headers = HeaderMap::new();
    cookies.apply(target, &mut headers)?;
    let primary = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .into_iter()
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().strip_prefix("__Secure-1PSID="))
        .filter(|value| !value.is_empty())
        .count();
    if primary != 1 {
        return Err(GatewayError::unauthorized(
            "Gemini Web Cookie bundle has no unambiguous active login; import a fresh session.",
        )
        .with_provider(super::PROVIDER)
        .with_code(GEMINI_WEB_SESSION_INVALID_CODE));
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn scoped_web_session_fails_closed_without_one_active_primary() {
    use serde_json::json;
    let target = "https://gemini.google.com/app";
    let current = json!({"name":"__Secure-1PSID","value":"fixture-one","domain":".google.com","path":"/","secure":true});
    let mut expired = current.clone();
    expired["expires"] = json!(1);
    let mut ambiguous = current.clone();
    ambiguous["domain"] = json!("gemini.google.com");
    ambiguous["value"] = json!("fixture-two");
    for (items, active) in [
        (vec![current.clone(), expired.clone()], true),
        (vec![expired], false),
        (vec![current, ambiguous], false),
    ] {
        let cookies =
            SessionCookies::from_storage_state(target, &json!({"cookies":items})).unwrap();
        assert_eq!(require_primary(&cookies, target).is_ok(), active);
    }
}

impl Deref for HttpSession {
    type Target = SessionCookies;
    fn deref(&self) -> &Self::Target {
        &self.cookies
    }
}
impl DerefMut for HttpSession {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.cookies
    }
}
