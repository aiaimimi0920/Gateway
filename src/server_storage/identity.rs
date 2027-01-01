//! Deterministic provider/credential identity extraction and non-secret freshness resolution.
//!
//! Credentials are never matched solely by email, display name, or provider label.
//! All digests are one-way SHA-256 hashes so secrets never appear in reports or logs.

use crate::routing::config::{ProviderConfigYaml, ProviderCredentialYaml};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

/// Non-secret credential freshness comparison result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FreshnessDecision {
    InSync,
    PromoteYamlNonEmpty,
    KeepPgNonEmpty,
    PromoteYamlValidOverExpiredPg,
    KeepPgValidOverExpiredYaml,
    PromoteYamlNewerExpiry,
    KeepPgNewerExpiry,
    PromoteYamlOverPgAuthFailure,
    AmbiguousConflict,
}

/// Extract a verified immutable identity key from a route-document credential.
/// Returns `None` if no unambiguous external identity exists (never falls back to email/name).
pub fn yaml_credential_stable_identity(cred: &ProviderCredentialYaml) -> Option<String> {
    if let Some(account_id) = header_ci(&cred.headers, "chatgpt-account-id")
        .or_else(|| jwt_chatgpt_account_id(cred.api_key.as_deref()))
    {
        return Some(format!("chatgpt_account:{account_id}"));
    }
    if let Some(ctx) = &cred.grok_oauth {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(id) = first_non_empty_str(&value, &["account_id", "user_id", "subject", "id"]) {
            return Some(format!("grok_oauth:{id}"));
        }
    }
    if let Some(ctx) = &cred.kiro_oauth {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(id) = first_non_empty_str(
            &value,
            &["profile_arn", "account_id", "client_id", "subject"],
        ) {
            return Some(format!("kiro_oauth:{id}"));
        }
    }
    if let Some(ctx) = &cred.quick_oauth {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(id) = first_non_empty_str(&value, &["tenant_id", "account_id", "subject"]) {
            return Some(format!("quick_oauth:{id}"));
        }
    }
    if let Some(ctx) = &cred.vertex_oauth {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(id) = first_non_empty_str(&value, &["project_id", "subject", "client_email"]) {
            return Some(format!("vertex_oauth:{id}"));
        }
    }
    if let Some(ctx) = &cred.dim_oauth {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(sub) = first_non_empty_str(&value, &["subject", "user_id", "account_id"]) {
            let site = first_non_empty_str(&value, &["site"]).unwrap_or_default();
            return Some(format!("dim_oauth:{site}:{sub}"));
        }
    }
    if let Some(ctx) = &cred.nous_portal {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(sub) = first_non_empty_str(&value, &["subject", "account_id", "user_id"]) {
            return Some(format!("nous_portal:{sub}"));
        }
    }
    if let Some(ctx) = &cred.lobsterai {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(sub) = first_non_empty_str(&value, &["user_id", "account_id", "subject"]) {
            return Some(format!("lobsterai:{sub}"));
        }
    }
    if let Some(ctx) = &cred.luma_oauth {
        let value = serde_json::to_value(ctx).ok()?;
        if let Some(sub) = first_non_empty_str(&value, &["subject", "client_id", "account_id"]) {
            return Some(format!("luma_oauth:{sub}"));
        }
    }
    None
}

/// Extract a verified immutable identity key from a PostgreSQL credential JSON payload.
pub fn pg_credential_stable_identity(payload: &Value, source_path: Option<&str>) -> Option<String> {
    if let Some(account_id) = payload_header_ci(payload, "chatgpt-account-id")
        .or_else(|| jwt_chatgpt_account_id(payload_secret_str(payload, &["apiKey", "api_key"])))
    {
        return Some(format!("chatgpt_account:{account_id}"));
    }
    for (field, prefix, keys) in [
        (
            "grok_oauth",
            "grok_oauth",
            &["account_id", "user_id", "subject", "id"][..],
        ),
        (
            "kiro_oauth",
            "kiro_oauth",
            &["profile_arn", "account_id", "client_id", "subject"][..],
        ),
        (
            "quick_oauth",
            "quick_oauth",
            &["tenant_id", "account_id", "subject"][..],
        ),
        (
            "vertex_oauth",
            "vertex_oauth",
            &["project_id", "subject", "client_email"][..],
        ),
        (
            "nous_portal",
            "nous_portal",
            &["subject", "account_id", "user_id"][..],
        ),
        (
            "lobsterai",
            "lobsterai",
            &["user_id", "account_id", "subject"][..],
        ),
        (
            "luma_oauth",
            "luma_oauth",
            &["subject", "client_id", "account_id"][..],
        ),
    ] {
        if let Some(ctx) = payload.get(field) {
            if let Some(id) = first_non_empty_str(ctx, keys) {
                return Some(format!("{prefix}:{id}"));
            }
        }
    }
    if let Some(ctx) = payload.get("dim_oauth") {
        if let Some(sub) = first_non_empty_str(ctx, &["subject", "user_id", "account_id"]) {
            let site = first_non_empty_str(ctx, &["site"]).unwrap_or_default();
            return Some(format!("dim_oauth:{site}:{sub}"));
        }
    }
    if let Some(path) = source_path.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(format!("source_path:{path}"));
    }
    None
}

/// Non-secret SHA-256 fingerprint of a static (non-OAuth) credential's `(base_url, api_key)`
/// so identical static credentials under different IDs can be safely linked without colliding.
pub fn static_key_fingerprint(base_url: Option<&str>, api_key: Option<&str>) -> Option<String> {
    let key = api_key?.trim();
    if key.is_empty() {
        return None;
    }
    let normalized_url = normalize_base_url(base_url.unwrap_or_default());
    let mut hasher = Sha256::new();
    hasher.update(b"gateway-static-key-v1:");
    hasher.update(normalized_url.as_bytes());
    hasher.update(b"\0");
    hasher.update(key.as_bytes());
    Some(format!("static_key:{}", hex::encode(hasher.finalize())))
}

/// Non-secret SHA-256 digest of canonical auth material (access token, refresh token,
/// auth_token, expires_at, OAuth contexts) used to detect real credential rotations.
pub fn yaml_auth_material_digest(cred: &ProviderCredentialYaml) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"gateway-auth-digest-v1:");
    hash_opt(&mut hasher, "api_key", cred.api_key.as_deref());
    hash_opt(&mut hasher, "auth_token", cred.auth_token.as_deref());
    hash_opt(&mut hasher, "refresh_token", cred.refresh_token.as_deref());
    hash_opt(&mut hasher, "expires_at", cred.expires_at.as_deref());
    hash_opt(
        &mut hasher,
        "accio_sgcookie",
        cred.accio_sgcookie.as_deref(),
    );
    if let Some(account_id) = header_ci(&cred.headers, "chatgpt-account-id") {
        hash_opt(&mut hasher, "chatgpt_account_id", Some(account_id.as_str()));
    }
    hex::encode(hasher.finalize())
}

pub fn provider_default_auth_material_digest(provider: &ProviderConfigYaml) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"gateway-auth-digest-v1:");
    hash_opt(&mut hasher, "api_key", Some(provider.api_key.as_str()));
    hash_opt(&mut hasher, "auth_token", provider.auth_token.as_deref());
    hash_opt(&mut hasher, "refresh_token", None);
    hash_opt(&mut hasher, "expires_at", provider.expires_at.as_deref());
    hash_opt(&mut hasher, "accio_sgcookie", None);
    if let Some(account_id) = header_ci(&provider.headers, "chatgpt-account-id") {
        hash_opt(&mut hasher, "chatgpt_account_id", Some(account_id.as_str()));
    }
    hex::encode(hasher.finalize())
}

pub fn pg_auth_material_digest(payload: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"gateway-auth-digest-v1:");
    hash_opt(
        &mut hasher,
        "api_key",
        payload_secret_str(payload, &["api_key", "apiKey"]),
    );
    hash_opt(
        &mut hasher,
        "auth_token",
        payload_secret_str(payload, &["auth_token", "authToken"]),
    );
    hash_opt(
        &mut hasher,
        "refresh_token",
        payload_secret_str(payload, &["refresh_token", "refreshToken"]),
    );
    hash_opt(
        &mut hasher,
        "expires_at",
        payload_secret_str(payload, &["expires_at", "expiresAt"]),
    );
    hash_opt(
        &mut hasher,
        "accio_sgcookie",
        payload_secret_str(payload, &["accio_sgcookie", "accioSgcookie"]),
    );
    if let Some(account_id) = payload_header_ci(payload, "chatgpt-account-id") {
        hash_opt(&mut hasher, "chatgpt_account_id", Some(account_id.as_str()));
    }
    hex::encode(hasher.finalize())
}

pub fn short_digest(hex_digest: &str) -> String {
    let prefix: String = hex_digest.chars().take(12).collect();
    format!("sha256:{prefix}")
}

pub fn normalize_base_url(raw: &str) -> String {
    raw.trim().trim_end_matches('/').to_ascii_lowercase()
}

pub fn extract_effective_expiry(
    expires_at: Option<&str>,
    access_token: Option<&str>,
) -> Option<OffsetDateTime> {
    if let Some(parsed) = expires_at
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(|value| OffsetDateTime::parse(value, &Rfc3339).ok())
    {
        return Some(parsed);
    }
    jwt_exp_claim(access_token?)
}

pub fn pg_payload_expiry(payload: &Value) -> Option<OffsetDateTime> {
    let explicit = payload_secret_str(payload, &["expires_at", "expiresAt"]);
    let access = payload_secret_str(payload, &["api_key", "apiKey"]);
    extract_effective_expiry(explicit, access)
}

pub fn payload_has_secret_material(payload: &Value) -> bool {
    payload_secret_str(payload, &["api_key", "apiKey", "auth_token", "authToken"])
        .is_some_and(|v| !v.trim().is_empty())
        || payload_secret_str(payload, &["refresh_token", "refreshToken"])
            .is_some_and(|v| !v.trim().is_empty())
}

pub fn yaml_has_secret_material(cred: &ProviderCredentialYaml) -> bool {
    cred.api_key
        .as_deref()
        .is_some_and(|v| !v.trim().is_empty())
        || cred
            .auth_token
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty())
        || cred
            .refresh_token
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty())
}

pub fn pg_last_error_is_auth_failure(last_error: Option<&str>) -> bool {
    let Some(error) = last_error else {
        return false;
    };
    let lower = error.to_ascii_lowercase();
    lower.contains("token_expired")
        || lower.contains("token_invalidated")
        || lower.contains("token_revoked")
        || lower.contains("invalid_api_key")
        || lower.contains("invalid api key")
        || lower.contains("unauthorized")
        || lower.contains("401")
}

/// Compare verified credential freshness between YAML and PostgreSQL.
/// Never blindly trusts file mtime and never lets an expired/older token overwrite a valid newer one.
pub fn resolve_credential_freshness(
    now: OffsetDateTime,
    yaml_digest: &str,
    pg_digest: &str,
    yaml_has_secret: bool,
    pg_has_secret: bool,
    yaml_expiry: Option<OffsetDateTime>,
    pg_expiry: Option<OffsetDateTime>,
    pg_last_error: Option<&str>,
) -> FreshnessDecision {
    if yaml_digest == pg_digest {
        return FreshnessDecision::InSync;
    }
    if yaml_has_secret && !pg_has_secret {
        return FreshnessDecision::PromoteYamlNonEmpty;
    }
    if !yaml_has_secret && pg_has_secret {
        return FreshnessDecision::KeepPgNonEmpty;
    }
    match (yaml_expiry, pg_expiry) {
        (Some(y_exp), Some(p_exp)) => {
            let y_valid = y_exp > now;
            let p_valid = p_exp > now;
            if y_valid && !p_valid {
                FreshnessDecision::PromoteYamlValidOverExpiredPg
            } else if p_valid && !y_valid {
                FreshnessDecision::KeepPgValidOverExpiredYaml
            } else if y_exp > p_exp {
                FreshnessDecision::PromoteYamlNewerExpiry
            } else if p_exp > y_exp {
                FreshnessDecision::KeepPgNewerExpiry
            } else if pg_last_error_is_auth_failure(pg_last_error) {
                FreshnessDecision::PromoteYamlOverPgAuthFailure
            } else {
                FreshnessDecision::AmbiguousConflict
            }
        }
        (Some(y_exp), None) if y_exp > now => FreshnessDecision::PromoteYamlValidOverExpiredPg,
        (None, Some(p_exp)) if p_exp > now => FreshnessDecision::KeepPgValidOverExpiredYaml,
        _ => {
            if pg_last_error_is_auth_failure(pg_last_error) {
                FreshnessDecision::PromoteYamlOverPgAuthFailure
            } else {
                FreshnessDecision::AmbiguousConflict
            }
        }
    }
}

pub fn header_ci(headers: &std::collections::HashMap<String, String>, key: &str) -> Option<String> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

pub fn payload_header_ci(payload: &Value, key: &str) -> Option<String> {
    payload
        .get("headers")
        .and_then(Value::as_object)
        .and_then(|map| {
            map.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .and_then(|(_, v)| v.as_str())
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        })
}

pub fn payload_secret_str<'a>(payload: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(value) = payload.get(*key).and_then(Value::as_str) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn first_non_empty_str(value: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(text) = value
            .get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(text.to_string());
        }
    }
    None
}

fn jwt_payload(token: &str) -> Option<Value> {
    let segment = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(segment).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn jwt_chatgpt_account_id(token: Option<&str>) -> Option<String> {
    let payload = jwt_payload(token?)?;
    payload
        .get("https://api.openai.com/auth")
        .and_then(|auth| auth.get("chatgpt_account_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn jwt_exp_claim(token: &str) -> Option<OffsetDateTime> {
    let payload = jwt_payload(token)?;
    let exp = payload.get("exp").and_then(Value::as_i64)?;
    OffsetDateTime::from_unix_timestamp(exp).ok()
}

fn hash_opt(hasher: &mut Sha256, label: &str, value: Option<&str>) {
    hasher.update(label.as_bytes());
    hasher.update(b"=");
    if let Some(val) = value.map(str::trim) {
        hasher.update(val.as_bytes());
    }
    hasher.update(b"\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_newer_token_always_beats_expired_token() {
        let now = OffsetDateTime::parse("2027-01-01T05:36:00Z", &Rfc3339).unwrap();
        let yaml_exp = OffsetDateTime::parse("2027-01-11T05:22:00Z", &Rfc3339).unwrap();
        let pg_exp = OffsetDateTime::parse("2026-12-31T14:19:00Z", &Rfc3339).unwrap();

        assert_eq!(
            resolve_credential_freshness(
                now,
                "digest-new",
                "digest-old",
                true,
                true,
                Some(yaml_exp),
                Some(pg_exp),
                Some("HTTP 401 token_expired"),
            ),
            FreshnessDecision::PromoteYamlValidOverExpiredPg
        );
        assert_eq!(
            resolve_credential_freshness(
                now,
                "digest-old",
                "digest-new",
                true,
                true,
                Some(pg_exp),
                Some(yaml_exp),
                None,
            ),
            FreshnessDecision::KeepPgValidOverExpiredYaml
        );
    }

    #[test]
    fn static_keys_without_expiry_or_auth_failure_require_explicit_resolution() {
        let now = OffsetDateTime::now_utc();
        assert_eq!(
            resolve_credential_freshness(now, "d1", "d2", true, true, None, None, None),
            FreshnessDecision::AmbiguousConflict
        );
    }

    #[test]
    fn extracts_chatgpt_account_id_from_header_or_jwt_not_email() {
        let jwt = format!(
            "e30.{}.sig",
            URL_SAFE_NO_PAD.encode(
                serde_json::json!({
                    "email": "vmjcv222@example.com",
                    "https://api.openai.com/auth": { "chatgpt_account_id": "acct-vmjcv222" }
                })
                .to_string()
            )
        );
        let payload = serde_json::json!({
            "apiKey": jwt,
            "accountName": "vmjcv222@example.com"
        });
        assert_eq!(
            pg_credential_stable_identity(&payload, None).as_deref(),
            Some("chatgpt_account:acct-vmjcv222")
        );
        let email_only = serde_json::json!({
            "apiKey": "sk-plain",
            "accountName": "vmjcv222@example.com"
        });
        assert_eq!(pg_credential_stable_identity(&email_only, None), None);
    }
}
