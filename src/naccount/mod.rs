//! Unified NAccount 3.5.1+ OIDC PKCE session for Gateway Console (`Gateway Desktop` client).
mod callback;
#[cfg(test)]
mod callback_tests;
mod oidc;
mod store;
mod transport;

pub use callback::{callback_html, extract_callback_code, parse_callback_query, CallbackOutcome};

use crate::{console::ConsoleConfig, error::GatewayError, local_runtime::LocalRuntime};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use callback::{callback_uri, serve_fallback_callback};
use oidc::{extract_jwt_kid, jwks_has_kid, verify_id_token, DiscoveryMetadata, VerifiedIdToken};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};
use std::{
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use store::{
    apply_tokens_and_profile, load_sealed_disk, public_view, save_sealed_disk, NAccountRecord,
};
use tokio::{sync::Mutex, task::JoinHandle};

pub const ISSUER: &str = "https://auth.aiaimimi.com";
pub const ACCOUNT_CENTER_URL: &str = "https://account.aiaimimi.com/";
pub const DEFAULT_CLIENT_ID: &str =
    "70a97d9c068bA2C9073128f9DDfd525e5B13A58a84B08A3d95ed8A8bd492d405";
pub const PRIMARY_CALLBACK_PORT: u16 = 4200;
pub const FALLBACK_CALLBACK_PORT: u16 = 14285;
const PENDING_TTL_SECS: u64 = 600;
const METADATA_CACHE_TTL: Duration = Duration::from_secs(600);

#[derive(Debug, Default)]
pub struct NAccountRuntime {
    inner: Mutex<RuntimeInner>,
    callback_stop: crate::state::GatewayShutdownHandle,
    metadata_cache: parking_lot::Mutex<Option<(String, Instant, DiscoveryMetadata)>>,
    jwks_cache: parking_lot::Mutex<Option<(String, Instant, Value)>>,
    issuer_override: parking_lot::RwLock<Option<String>>,
}

#[derive(Debug, Default)]
struct RuntimeInner {
    hydrated_issuer: Option<String>,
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
        *self.metadata_cache.lock() = None;
        *self.jwks_cache.lock() = None;
    }

    pub fn close(&self) {
        self.callback_stop.request("gateway drain");
    }

    async fn resolve_discovery(&self, issuer: &str) -> Result<DiscoveryMetadata, GatewayError> {
        if let Some((cached_issuer, at, meta)) = self.metadata_cache.lock().clone() {
            if cached_issuer == issuer && at.elapsed() < METADATA_CACHE_TTL {
                return Ok(meta);
            }
        }
        let fresh = transport::fetch_discovery(issuer).await?;
        *self.metadata_cache.lock() = Some((issuer.to_owned(), Instant::now(), fresh.clone()));
        Ok(fresh)
    }

    async fn verify_token_with_jwks(
        &self,
        issuer: &str,
        client_id: &str,
        jwks_uri: &str,
        id_token: &str,
    ) -> Result<VerifiedIdToken, GatewayError> {
        let kid = extract_jwt_kid(id_token)?;
        let cached = self.jwks_cache.lock().clone().and_then(|(uri, at, jwks)| {
            (uri == jwks_uri && at.elapsed() < METADATA_CACHE_TTL && jwks_has_kid(&jwks, &kid))
                .then_some(jwks)
        });
        let jwks = match cached {
            Some(jwks) => jwks,
            None => {
                let fetched = transport::fetch_jwks(jwks_uri).await?;
                *self.jwks_cache.lock() =
                    Some((jwks_uri.to_owned(), Instant::now(), fetched.clone()));
                fetched
            }
        };
        verify_id_token(issuer, client_id, id_token, &jwks, now_secs())
    }

    fn ensure_hydrated(
        inner: &mut RuntimeInner,
        issuer: &str,
        config: &ConsoleConfig,
        local: Option<&LocalRuntime>,
    ) {
        if inner.hydrated_issuer.as_deref() != Some(issuer) {
            inner.current = load_sealed_disk(issuer, config, local);
            inner.hydrated_issuer = Some(issuer.to_owned());
        }
        if inner.current.as_ref().is_some_and(|rec| {
            rec.issuer != issuer
                || (rec.access_token.is_empty()
                    && now_secs().saturating_sub(rec.started_at) >= PENDING_TTL_SECS)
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
            &issuer,
            &state.config.console,
            state.local_runtime.as_ref(),
        );
        match action {
            "status" => Ok(public_view(&issuer, inner.current.as_ref())),
            "start" => {
                if self.callback_stop.is_requested() {
                    return Err(GatewayError::service_unavailable("Gateway is draining"));
                }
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
                let client_id = configured_client_id()?;
                // Fail closed before launching the browser if the new OIDC issuer is unreachable
                // or its discovery contract does not match `PUBLIC_INTEGRATION.md`.
                let _ = self.resolve_discovery(&issuer).await?;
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
                    inner.fallback_listener = Some(tokio::spawn(serve_fallback_callback(
                        listener, runtime, app_state,
                    )));
                    callback_uri(FALLBACK_CALLBACK_PORT)
                };
                let record = NAccountRecord {
                    issuer: issuer.clone(),
                    client_id,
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
                if record.refresh_token.is_empty() || record.issuer != issuer {
                    save_sealed_disk(&state.config.console, state.local_runtime.as_ref(), None)?;
                    inner.current = None;
                    return Ok(public_view(&issuer, None));
                }
                let discovery = match self.resolve_discovery(&issuer).await {
                    Ok(meta) => meta,
                    Err(_) => return Ok(public_view(&issuer, Some(&record))),
                };
                let token_res = transport::exchange_token(
                    &discovery.token_endpoint,
                    &[
                        ("grant_type", "refresh_token"),
                        ("client_id", record.client_id.as_str()),
                        ("refresh_token", record.refresh_token.as_str()),
                    ],
                )
                .await;
                let token = match token_res {
                    Ok(val) => val,
                    Err(err) if matches!(err.http_status, Some(400 | 401)) => {
                        save_sealed_disk(
                            &state.config.console,
                            state.local_runtime.as_ref(),
                            None,
                        )?;
                        inner.current = None;
                        return Ok(public_view(&issuer, None));
                    }
                    Err(_) => return Ok(public_view(&issuer, Some(&record))),
                };
                let verified_id = if let Some(raw_id) = token
                    .get("id_token")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    match self
                        .verify_token_with_jwks(
                            &issuer,
                            &record.client_id,
                            &discovery.jwks_uri,
                            raw_id,
                        )
                        .await
                    {
                        Ok(verified) => Some(verified),
                        Err(_) => {
                            save_sealed_disk(
                                &state.config.console,
                                state.local_runtime.as_ref(),
                                None,
                            )?;
                            inner.current = None;
                            return Ok(public_view(&issuer, None));
                        }
                    }
                } else {
                    None
                };
                let access = token["access_token"].as_str().unwrap_or_default();
                let profile =
                    match transport::fetch_profile(&discovery.userinfo_endpoint, access).await {
                        Ok(val) => val,
                        Err(err) if err.http_status == Some(401) => {
                            save_sealed_disk(
                                &state.config.console,
                                state.local_runtime.as_ref(),
                                None,
                            )?;
                            inner.current = None;
                            return Ok(public_view(&issuer, None));
                        }
                        Err(err) => return Err(err),
                    };
                apply_tokens_and_profile(
                    &issuer,
                    &mut record,
                    &token,
                    verified_id.as_ref(),
                    &profile,
                )?;
                save_sealed_disk(
                    &state.config.console,
                    state.local_runtime.as_ref(),
                    Some(&record),
                )?;
                let out = public_view(&issuer, Some(&record));
                inner.current = Some(record);
                Ok(out)
            }
            "logout" => {
                save_sealed_disk(&state.config.console, state.local_runtime.as_ref(), None)?;
                if let Some(handle) = inner.fallback_listener.take() {
                    handle.abort();
                }
                let prev = inner.current.take();
                let revoked = match prev {
                    Some(rec) if !rec.refresh_token.is_empty() && rec.issuer == issuer => {
                        match self.resolve_discovery(&issuer).await {
                            Ok(meta) => {
                                transport::revoke_refresh_token(
                                    &meta.revocation_endpoint,
                                    &rec.client_id,
                                    &rec.refresh_token,
                                )
                                .await
                            }
                            Err(_) => false,
                        }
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

    pub(super) async fn finish_callback(
        &self,
        state: &crate::state::AppState,
        raw_query: &str,
        from_listener: bool,
    ) -> Result<(), GatewayError> {
        let issuer = self.issuer();
        let mut inner = self.inner.lock().await;
        Self::ensure_hydrated(
            &mut inner,
            &issuer,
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
        let outcome =
            parse_callback_query(raw_query, &pending.state, pending.started_at, now_secs())?;
        // State matched a live pending transaction: consume it immediately (single-use).
        let mut pending = inner.current.take().expect("pending validated under lock");
        if let Some(handle) = inner.fallback_listener.take() {
            if !from_listener {
                handle.abort();
            }
        }
        let code = match outcome {
            CallbackOutcome::Authorized(code) => code,
            CallbackOutcome::ProviderError => {
                return Err(GatewayError::bad_request(
                    "NAccount authorization was cancelled or denied",
                )
                .with_code("naccount_authorization_denied"));
            }
        };
        let discovery = self.resolve_discovery(&issuer).await?;
        let token = transport::exchange_token(
            &discovery.token_endpoint,
            &[
                ("grant_type", "authorization_code"),
                ("client_id", pending.client_id.as_str()),
                ("code", code.as_str()),
                ("redirect_uri", pending.redirect_uri.as_str()),
                ("code_verifier", pending.verifier.as_str()),
            ],
        )
        .await?;
        let raw_id_token = token["id_token"].as_str().ok_or_else(|| {
            GatewayError::unauthorized("Missing NAccount ID token")
                .with_code("naccount_id_token_invalid")
        })?;
        let verified_id = self
            .verify_token_with_jwks(
                &issuer,
                &pending.client_id,
                &discovery.jwks_uri,
                raw_id_token,
            )
            .await?;
        let access = token["access_token"].as_str().unwrap_or_default();
        let profile = transport::fetch_profile(&discovery.userinfo_endpoint, access).await?;
        apply_tokens_and_profile(&issuer, &mut pending, &token, Some(&verified_id), &profile)?;
        save_sealed_disk(
            &state.config.console,
            state.local_runtime.as_ref(),
            Some(&pending),
        )?;
        inner.current = Some(pending);
        Ok(())
    }
}
