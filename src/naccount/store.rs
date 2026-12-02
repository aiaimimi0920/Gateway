//! Encrypted `.ng` persistence and safe public view projection for NAccount sessions.
use super::{configured_client_id, ACCOUNT_CENTER_URL};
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
    let mut url =
        reqwest::Url::parse(&format!("{issuer}/oauth2/v1/authorize")).expect("valid issuer");
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(record.verifier.as_bytes()));
    url.query_pairs_mut().extend_pairs([
        ("client_id", record.client_id.as_str()),
        ("response_type", "code"),
        ("redirect_uri", record.redirect_uri.as_str()),
        ("state", record.state.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("scope", "openid profile offline_access"),
        ("authorize_method", "redirect"),
        ("policy", "sign_in_or_sign_up"),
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
    record: &mut NAccountRecord,
    token: &Value,
    profile: &Value,
) -> Result<(), GatewayError> {
    let access = token["access_token"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 8192)
        .ok_or_else(|| {
            GatewayError::server_error("Missing NAccount access token")
                .with_code("naccount_response_invalid")
        })?;
    let principal = profile["authId"]
        .as_str()
        .or_else(|| profile["sub"].as_str())
        .filter(|s| !s.is_empty() && s.len() <= 200)
        .ok_or_else(|| {
            GatewayError::server_error("Missing NAccount subject")
                .with_code("naccount_response_invalid")
        })?;
    if !record.principal.is_empty() && record.principal != principal {
        return Err(
            GatewayError::unauthorized("NAccount identity changed during refresh")
                .with_code("naccount_identity_changed"),
        );
    }
    record.principal = principal.to_owned();
    let nickname: String = profile["nickname"]
        .as_str()
        .or_else(|| profile["preferred_username"].as_str())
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
        principal.chars().take(200).collect()
    };
    record.email = email;
    record.avatar_url = sanitize_avatar_url(
        profile["picture"]
            .as_str()
            .or_else(|| profile["avatar"].as_str()),
    );
    record.access_token = access.to_owned();
    if let Some(refresh) = token["refresh_token"].as_str() {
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
    config: &ConsoleConfig,
    local: Option<&LocalRuntime>,
) -> Option<NAccountRecord> {
    let local = local?;
    let store = RouteConfigPersistence::new(&config.state_dir, &config.routes_file).ok()?;
    let path = store.state_root().join(SESSION_FILE);
    store.validate_optional_managed_file(&path).ok()?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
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
    (!record.access_token.is_empty()).then_some(record)
}

pub(super) fn save_sealed_disk(
    config: &ConsoleConfig,
    local: Option<&LocalRuntime>,
    record: Option<&NAccountRecord>,
) {
    let Some(local) = local else {
        return;
    };
    let Ok(store) = RouteConfigPersistence::new(&config.state_dir, &config.routes_file) else {
        return;
    };
    let Ok(guard) = store.try_writer_lock() else {
        return;
    };
    let path = store.state_root().join(SESSION_FILE);
    match record.filter(|r| !r.access_token.is_empty()) {
        Some(record) => {
            if let Ok(plain) = serde_json::to_vec(record) {
                if let Ok(ciphertext) = local.seal_naccount(&plain) {
                    let _ = store.atomic_write_json_locked(
                        &guard,
                        &path,
                        &SealedEnvelope {
                            sealed: true,
                            ciphertext,
                        },
                    );
                }
            }
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}
