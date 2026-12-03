//! Encrypted `.ng` persistence and safe public view projection for NAccount 3.5.1+ sessions.
use super::{configured_client_id, oidc::VerifiedIdToken, ACCOUNT_CENTER_URL};
use crate::{
    console::{ConsoleConfig, RouteConfigPersistence},
    error::GatewayError,
    local_runtime::LocalRuntime,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;

const SESSION_FILE: &str = "naccount-session.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct NAccountRecord {
    #[serde(default)]
    pub issuer: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub state: String,
    pub verifier: String,
    pub started_at: u64,
    pub access_token: String,
    pub refresh_token: String,
    pub principal: String,
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub avatar_url: String,
}

#[derive(Serialize, Deserialize)]
struct SealedEnvelope {
    sealed: bool,
    ciphertext: String,
}

pub(super) fn authorization_url(issuer: &str, record: &NAccountRecord) -> String {
    let mut url = reqwest::Url::parse(&format!("{issuer}/login")).expect("valid issuer");
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(record.verifier.as_bytes()));
    url.query_pairs_mut().extend_pairs([
        ("client_id", record.client_id.as_str()),
        ("redirect_uri", record.redirect_uri.as_str()),
        ("response_type", "code"),
        ("scope", "openid profile offline_access"),
        ("state", record.state.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ]);
    url.into()
}

fn sanitize_avatar_url(raw: Option<&str>) -> String {
    let Some(value) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return String::new();
    };
    if value.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return String::new();
    }
    if value.len() <= 65_536
        && (value.starts_with("data:image/png;base64,")
            || value.starts_with("data:image/jpeg;base64,")
            || value.starts_with("data:image/webp;base64,"))
    {
        return value.to_owned();
    }
    if value.len() <= 512 && value.starts_with("https://") {
        if let Ok(parsed) = reqwest::Url::parse(value) {
            if parsed.scheme() == "https"
                && parsed.username().is_empty()
                && parsed.password().is_none()
                && parsed.fragment().is_none()
            {
                return parsed.into();
            }
        }
    }
    String::new()
}

pub(super) fn public_view(issuer: &str, record: Option<&NAccountRecord>) -> Value {
    match record {
        Some(acc) if !acc.access_token.is_empty() => json!({
            "status": "signed_in",
            "principal": acc.principal,
            "name": acc.name,
            "email": acc.email,
            "avatarUrl": acc.avatar_url,
            "accountCenterUrl": ACCOUNT_CENTER_URL,
        }),
        Some(acc) => json!({
            "status": "pending",
            "requestId": acc.state,
            "authorizationUrl": authorization_url(issuer, acc),
        }),
        None => json!({
            "status": "signed_out",
            "configured": configured_client_id().is_ok(),
            "accountCenterUrl": ACCOUNT_CENTER_URL,
        }),
    }
}

pub(super) fn apply_tokens_and_profile(
    issuer: &str,
    record: &mut NAccountRecord,
    token: &Value,
    verified_id: Option<&VerifiedIdToken>,
    profile: &Value,
) -> Result<(), GatewayError> {
    let access = token["access_token"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 8192)
        .ok_or_else(|| {
            GatewayError::server_error("Missing NAccount access token")
                .with_code("naccount_response_invalid")
        })?;
    let subject = profile["sub"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 200 && !s.chars().any(char::is_control))
        .ok_or_else(|| {
            GatewayError::server_error("Missing NAccount userinfo sub")
                .with_code("naccount_response_invalid")
        })?;
    if let Some(verified) = verified_id {
        if verified.issuer != issuer || verified.subject != subject {
            return Err(GatewayError::unauthorized(
                "NAccount userinfo subject did not match verified ID token",
            )
            .with_code("naccount_identity_changed"));
        }
    }
    if !record.principal.is_empty() && (record.issuer != issuer || record.principal != subject) {
        return Err(
            GatewayError::unauthorized("NAccount identity changed during refresh")
                .with_code("naccount_identity_changed"),
        );
    }
    record.issuer = issuer.to_owned();
    record.principal = subject.to_owned();
    let nickname: String = profile["nickname"]
        .as_str()
        .or_else(|| profile["preferred_username"].as_str())
        .or_else(|| verified_id.and_then(|v| v.display_name.as_deref()))
        .map(str::trim)
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect();
    let email: String = profile["email"]
        .as_str()
        .map(str::trim)
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect();
    record.name = if !nickname.is_empty() {
        nickname
    } else if !email.is_empty() {
        email.clone()
    } else {
        subject.chars().take(200).collect()
    };
    record.email = email;
    record.avatar_url = sanitize_avatar_url(
        profile["picture"]
            .as_str()
            .or_else(|| profile["avatar"].as_str()),
    );
    record.access_token = access.to_owned();
    // NAccount 3.5.1 refresh returns a fresh access token without rotating refresh_token;
    // preserve the existing refresh_token whenever the response omits it.
    if let Some(refresh) = token.get("refresh_token").filter(|v| !v.is_null()) {
        let refresh = refresh.as_str().ok_or_else(|| {
            GatewayError::server_error("Invalid NAccount refresh token")
                .with_code("naccount_response_invalid")
        })?;
        if refresh.is_empty() || refresh.len() > 8192 {
            return Err(GatewayError::server_error("Invalid NAccount refresh token")
                .with_code("naccount_response_invalid"));
        }
        record.refresh_token = refresh.to_owned();
    }
    record.verifier.clear();
    record.state.clear();
    Ok(())
}

pub(super) fn load_sealed_disk(
    expected_issuer: &str,
    config: &ConsoleConfig,
    local: Option<&LocalRuntime>,
) -> Option<NAccountRecord> {
    let local = local?;
    let store = RouteConfigPersistence::new(&config.state_dir, &config.routes_file).ok()?;
    let path = store.state_root().join(SESSION_FILE);
    store.validate_optional_managed_file(&path).ok()?;
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .ok()?
        .take(65_537)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 65_536 {
        return None;
    }
    let env: SealedEnvelope = serde_json::from_slice(&bytes).ok()?;
    if !env.sealed {
        return None;
    }
    let plain = local.open_naccount(&env.ciphertext).ok()?;
    let record: NAccountRecord = serde_json::from_slice(&plain).ok()?;
    if record.access_token.is_empty() || record.issuer != expected_issuer {
        return None;
    }
    Some(record)
}

fn persistence_error() -> GatewayError {
    GatewayError::service_unavailable("Could not update the local NAccount session")
        .with_code("naccount_session_storage_unavailable")
}

pub(super) fn save_sealed_disk(
    config: &ConsoleConfig,
    local: Option<&LocalRuntime>,
    record: Option<&NAccountRecord>,
) -> Result<(), GatewayError> {
    let Some(local) = local else {
        return Ok(());
    };
    let store = RouteConfigPersistence::new(&config.state_dir, &config.routes_file)
        .map_err(|_| persistence_error())?;
    let guard = store.try_writer_lock().map_err(|_| persistence_error())?;
    let path = store.state_root().join(SESSION_FILE);
    let envelope = match record {
        Some(record) => Some(SealedEnvelope {
            sealed: true,
            ciphertext: local
                .seal_naccount(&encode_session(record)?)
                .map_err(|()| persistence_error())?,
        }),
        None => {
            store
                .validate_optional_managed_file(&path)
                .map_err(|_| persistence_error())?;
            if !path.try_exists().map_err(|_| persistence_error())? {
                return Ok(());
            }
            // Atomically replace the old credentials with a durable signed-out marker.
            None
        }
    };
    store
        .atomic_write_json_locked(&guard, &path, &envelope)
        .map_err(|_| persistence_error())
}

fn encode_session(record: &NAccountRecord) -> Result<Vec<u8>, GatewayError> {
    let mut bytes = serde_json::to_vec(record).map_err(|_| persistence_error())?;
    if bytes.len() > crate::local_runtime::NACCOUNT_SESSION_MAX_BYTES
        && !record.avatar_url.is_empty()
    {
        // Avatar display is optional; it must not crowd the credentials out of the envelope.
        let mut compact = record.clone();
        compact.avatar_url.clear();
        bytes = serde_json::to_vec(&compact).map_err(|_| persistence_error())?;
    }
    Ok(bytes)
}
