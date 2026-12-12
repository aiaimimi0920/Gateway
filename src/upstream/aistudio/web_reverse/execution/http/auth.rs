//! Request-local Cookie authentication. No browser, profile, API key account, or storage export.
use serde_json::Value;
use sha1::{Digest, Sha1};

use super::Fail;

pub(super) const ORIGIN: &str = "https://aistudio.google.com";
pub(super) const RPC: &str = "https://alkalimakersuite-pa.clients6.google.com/$rpc/google.internal.alkali.applications.makersuite.v1.MakerSuiteService/";
pub(super) const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:152.0) Gecko/20100101 Firefox/152.0";
const SIGNERS: [(&str, &str); 3] = [
    ("SAPISIDHASH", "SAPISID"),
    ("SAPISID1PHASH", "__Secure-1PAPISID"),
    ("SAPISID3PHASH", "__Secure-3PAPISID"),
];
const DOMAINS: [&str; 3] = [
    "google.com",
    "aistudio.google.com",
    "alkalimakersuite-pa.clients6.google.com",
];
const MATERIAL_LIMIT: usize = 32768;

pub(super) struct Cookie {
    pub(super) name: String,
    pub(super) value: String,
    domain: String,
    path: String,
    expires: f64,
    secure: bool,
    pub(super) http_only: bool,
}

pub(super) struct Bundle {
    pub(super) auth_user: String,
    cookies: Vec<Cookie>,
}

fn token_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&c))
}

fn cookie(raw: &Value) -> Option<Cookie> {
    let text = |key: &str| raw.get(key).and_then(Value::as_str).map(str::to_owned);
    let cookie = Cookie {
        name: text("name").filter(|n| token_name(n))?,
        value: text("value")
            .filter(|v| v.encode_utf16().count() <= 8192 && !v.contains([';', '\r', '\n', '\0']))?,
        domain: text("domain").filter(|d| DOMAINS.contains(&d.trim_start_matches('.')))?,
        path: text("path").filter(|p| p.starts_with('/'))?,
        expires: raw
            .get("expires")
            .and_then(Value::as_f64)
            .filter(|e| e.is_finite())?,
        secure: raw.get("secure").and_then(Value::as_bool)?,
        http_only: raw.get("httpOnly").is_some_and(truthy),
    };
    // Partitioned cookies belong to another top-level site; never replay them here.
    (!raw.get("partitionKey").is_some_and(truthy)).then_some(cookie)
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

pub(super) fn validate_bundle(raw: &Value) -> Result<Bundle, Fail> {
    let invalid = || Fail("aistudio_http_cookie_material_invalid");
    let auth_user = raw.get("authUser").and_then(Value::as_str);
    let auth_user =
        auth_user.filter(|u| (1..=3).contains(&u.len()) && u.bytes().all(|c| c.is_ascii_digit()));
    let cookies = raw
        .get("cookies")
        .and_then(Value::as_array)
        .filter(|c| c.len() <= 64);
    let size = serde_json::to_vec(raw).map_or(usize::MAX, |bytes| bytes.len());
    if raw.get("schemaVersion").and_then(Value::as_f64) != Some(1.0)
        || raw.get("provider").and_then(Value::as_str) != Some("aistudio-web")
        || size > MATERIAL_LIMIT
    {
        return Err(invalid());
    }
    let (Some(auth_user), Some(cookies)) = (auth_user, cookies) else {
        return Err(invalid());
    };
    let cookies = cookies
        .iter()
        .map(cookie)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(invalid)?;
    let bundle = Bundle {
        auth_user: auth_user.to_owned(),
        cookies,
    };
    authorization(&bundle, now_seconds())?;
    Ok(bundle)
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// RFC 6265 domain/path/secure/expiry matching, most specific path first.
pub(super) fn matching_cookies<'a>(bundle: &'a Bundle, target: &str) -> Vec<&'a Cookie> {
    let Ok(url) = url::Url::parse(target) else {
        return Vec::new();
    };
    let (host, path) = (url.host_str().unwrap_or_default(), url.path());
    let now = now_seconds() as f64;
    let mut found: Vec<&Cookie> = bundle
        .cookies
        .iter()
        .filter(|c| {
            let domain = c.domain.trim_start_matches('.');
            let host_ok = host == domain
                || c.domain.starts_with('.') && host.ends_with(&format!(".{domain}"));
            let prefix = if c.path.ends_with('/') {
                c.path.clone()
            } else {
                format!("{}/", c.path)
            };
            let path_ok = path == c.path || path.starts_with(&prefix);
            host_ok
                && path_ok
                && (!c.secure || url.scheme() == "https")
                && (c.expires < 0.0 || c.expires > now)
        })
        .collect();
    found.sort_by(|a, b| b.path.len().cmp(&a.path.len()));
    found
}

pub(super) fn cookie_header(bundle: &Bundle, target: &str) -> String {
    let pairs: Vec<String> = matching_cookies(bundle, target)
        .iter()
        .map(|c| format!("{}={}", c.name, c.value))
        .collect();
    pairs.join("; ")
}

fn authorization(bundle: &Bundle, timestamp: u64) -> Result<String, Fail> {
    let available = matching_cookies(bundle, &format!("{ORIGIN}/"));
    let mut signed = Vec::with_capacity(SIGNERS.len());
    for (label, name) in SIGNERS {
        let cookie = available
            .iter()
            .find(|c| c.name == name && !c.value.is_empty());
        let cookie = cookie.ok_or(Fail("aistudio_http_signing_cookie_missing"))?;
        let digest = Sha1::digest(format!("{timestamp} {} {ORIGIN}", cookie.value));
        signed.push(format!("{label} {timestamp}_{}", hex::encode(digest)));
    }
    Ok(signed.join(" "))
}

/// Ordered header list for one RPC; the caller may append the logging extension.
pub(super) fn request_headers(
    bundle: &Bundle,
    public_key: &str,
    visit_id: &str,
    target: &str,
) -> Result<Vec<(&'static str, String)>, Fail> {
    Ok(vec![
        ("Content-Type", "application/json+protobuf".into()),
        ("Authorization", authorization(bundle, now_seconds())?),
        ("Cookie", cookie_header(bundle, target)),
        ("User-Agent", USER_AGENT.into()),
        ("X-Goog-Api-Key", public_key.into()),
        ("X-Goog-Authuser", bundle.auth_user.clone()),
        ("X-User-Agent", "grpc-web-javascript/0.1".into()),
        ("X-Aistudio-Visit-Id", visit_id.into()),
        ("Origin", ORIGIN.into()),
        ("Referer", format!("{ORIGIN}/")),
        ("Accept", "*/*".into()),
        ("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8".into()),
        ("Sec-Fetch-Dest", "empty".into()),
        ("Sec-Fetch-Mode", "cors".into()),
        ("Sec-Fetch-Site", "same-site".into()),
    ])
}

#[cfg(test)]
pub(super) fn sign_for_test(bundle: &Bundle, timestamp: u64) -> Result<String, Fail> {
    authorization(bundle, timestamp)
}
