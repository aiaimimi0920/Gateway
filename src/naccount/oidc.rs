//! OIDC Discovery validation and RS256 ID-token JWKS verification for NAccount 3.5.1+.
//!
//! Enforces the NAccount `PUBLIC_INTEGRATION.md` contract:
//! - Exact issuer match (`https://auth.aiaimimi.com`, no trailing slash) and same-origin
//!   discovery endpoints (`authorization`, `token`, `userinfo`, `jwks`, `revocation`).
//! - Public SPA client support (`response_types_supported` includes `code`,
//!   `code_challenge_methods_supported` includes `S256`,
//!   `token_endpoint_auth_methods_supported` includes `none`,
//!   `id_token_signing_alg_values_supported` includes `RS256`).
//! - Strict RS256 JWT signature verification over JWKS RSA public keys (`kid` match,
//!   no embedded key headers) plus `iss`, `aud`, optional `azp`, `exp`, `iat`, and `sub`
//!   validation without requiring a `nonce` claim.

use crate::error::GatewayError;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde_json::Value;

const CLOCK_SKEW_SECS: u64 = 60;

#[derive(Clone, Debug)]
pub(super) struct DiscoveryMetadata {
    pub token_endpoint: String,
    pub userinfo_endpoint: String,
    pub jwks_uri: String,
    pub revocation_endpoint: String,
}

#[derive(Clone, Debug)]
pub(super) struct VerifiedIdToken {
    pub issuer: String,
    pub subject: String,
    pub display_name: Option<String>,
}

fn clean_token_atom(value: &str, max_len: usize) -> bool {
    !value.is_empty() && value.len() <= max_len && !value.bytes().any(|b| b <= 0x20 || b == 0x7f)
}

fn clean_claim_atom(value: &str, max_len: usize) -> bool {
    !value.is_empty() && value.len() <= max_len && !value.chars().any(char::is_control)
}

fn declares(doc: &Value, field: &str, expected: &str) -> bool {
    doc[field].as_array().is_some_and(|items| {
        !items.is_empty()
            && items.len() <= 64
            && items.iter().any(|item| item.as_str() == Some(expected))
    })
}

fn same_origin_endpoint(
    issuer_url: &reqwest::Url,
    raw: Option<&str>,
) -> Result<String, GatewayError> {
    let text = raw
        .filter(|s| !s.is_empty() && s.len() <= 2048 && !s.chars().any(char::is_control))
        .ok_or_else(|| {
            GatewayError::service_unavailable("NAccount discovery metadata is incomplete")
                .with_code("naccount_discovery_invalid")
        })?;
    let parsed = reqwest::Url::parse(text).map_err(|_| {
        GatewayError::service_unavailable("NAccount discovery endpoint URL is invalid")
            .with_code("naccount_discovery_invalid")
    })?;
    if parsed.origin() != issuer_url.origin()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(GatewayError::service_unavailable(
            "NAccount discovery endpoint crossed origin",
        )
        .with_code("naccount_discovery_invalid"));
    }
    Ok(parsed.into())
}

impl DiscoveryMetadata {
    pub fn parse(expected_issuer: &str, doc: &Value) -> Result<Self, GatewayError> {
        let issuer_url = reqwest::Url::parse(expected_issuer).map_err(|_| {
            GatewayError::service_unavailable("Invalid NAccount issuer URL")
                .with_code("naccount_discovery_invalid")
        })?;
        if doc["issuer"].as_str() != Some(expected_issuer)
            || !declares(doc, "response_types_supported", "code")
            || !declares(doc, "code_challenge_methods_supported", "S256")
            || !declares(doc, "token_endpoint_auth_methods_supported", "none")
            || !declares(doc, "id_token_signing_alg_values_supported", "RS256")
        {
            return Err(GatewayError::service_unavailable(
                "NAccount discovery metadata failed contract verification",
            )
            .with_code("naccount_discovery_invalid"));
        }
        let _authorization_endpoint =
            same_origin_endpoint(&issuer_url, doc["authorization_endpoint"].as_str())?;
        let token_endpoint = same_origin_endpoint(&issuer_url, doc["token_endpoint"].as_str())?;
        let userinfo_endpoint =
            same_origin_endpoint(&issuer_url, doc["userinfo_endpoint"].as_str())?;
        let jwks_uri = same_origin_endpoint(&issuer_url, doc["jwks_uri"].as_str())?;
        let revocation_endpoint =
            same_origin_endpoint(&issuer_url, doc["revocation_endpoint"].as_str())?;
        if let Some(logout) = doc.get("end_session_endpoint").and_then(Value::as_str) {
            let _ = same_origin_endpoint(&issuer_url, Some(logout))?;
        }
        Ok(Self {
            token_endpoint,
            userinfo_endpoint,
            jwks_uri,
            revocation_endpoint,
        })
    }
}

fn decode_jwt_json(segment: &str) -> Result<Value, GatewayError> {
    let bytes = URL_SAFE_NO_PAD.decode(segment).map_err(|_| {
        GatewayError::unauthorized("Malformed NAccount ID token encoding")
            .with_code("naccount_id_token_invalid")
    })?;
    if bytes.len() > 32_768 {
        return Err(
            GatewayError::unauthorized("NAccount ID token segment exceeded budget")
                .with_code("naccount_id_token_invalid"),
        );
    }
    let val: Value = serde_json::from_slice(&bytes).map_err(|_| {
        GatewayError::unauthorized("Malformed NAccount ID token JSON")
            .with_code("naccount_id_token_invalid")
    })?;
    if !val.is_object() {
        return Err(
            GatewayError::unauthorized("NAccount ID token segment is not a JSON object")
                .with_code("naccount_id_token_invalid"),
        );
    }
    Ok(val)
}

pub(super) fn extract_jwt_kid(token: &str) -> Result<String, GatewayError> {
    if !clean_token_atom(token, 32_768) {
        return Err(GatewayError::unauthorized("Malformed NAccount ID token")
            .with_code("naccount_id_token_invalid"));
    }
    let mut parts = token.split('.');
    let header_b64 = parts.next().ok_or_else(|| {
        GatewayError::unauthorized("Malformed NAccount ID token")
            .with_code("naccount_id_token_invalid")
    })?;
    if parts.next().is_none() || parts.next().is_none() || parts.next().is_some() {
        return Err(GatewayError::unauthorized("Malformed NAccount ID token")
            .with_code("naccount_id_token_invalid"));
    }
    let header = decode_jwt_json(header_b64)?;
    if header["alg"].as_str() != Some("RS256")
        || ["crit", "b64", "jku", "jwk", "x5u", "x5c"]
            .iter()
            .any(|forbidden| header.get(*forbidden).is_some())
    {
        return Err(
            GatewayError::unauthorized("Unsupported NAccount ID token header")
                .with_code("naccount_id_token_invalid"),
        );
    }
    header["kid"]
        .as_str()
        .filter(|kid| clean_claim_atom(kid, 256))
        .map(str::to_owned)
        .ok_or_else(|| {
            GatewayError::unauthorized("Missing NAccount ID token kid")
                .with_code("naccount_id_token_invalid")
        })
}

pub(super) fn jwks_has_kid(jwks: &Value, kid: &str) -> bool {
    jwks["keys"]
        .as_array()
        .is_some_and(|keys| keys.iter().any(|k| k["kid"].as_str() == Some(kid)))
}

fn select_rsa_key(jwks: &Value, kid: &str) -> Result<(Vec<u8>, Vec<u8>), GatewayError> {
    let keys = jwks["keys"]
        .as_array()
        .filter(|arr| !arr.is_empty() && arr.len() <= 32)
        .ok_or_else(|| {
            GatewayError::unauthorized("Invalid NAccount JWKS payload")
                .with_code("naccount_id_token_invalid")
        })?;
    let mut matches = keys.iter().filter(|k| k["kid"].as_str() == Some(kid));
    let key = matches.next().ok_or_else(|| {
        GatewayError::unauthorized("NAccount signing key kid not found in JWKS")
            .with_code("naccount_id_token_invalid")
    })?;
    if matches.next().is_some()
        || key["kty"].as_str() != Some("RSA")
        || key.get("alg").is_some_and(|v| v.as_str() != Some("RS256"))
        || key.get("use").is_some_and(|v| v.as_str() != Some("sig"))
        || ["d", "p", "q", "dp", "dq", "qi", "oth"]
            .iter()
            .any(|priv_field| key.get(*priv_field).is_some())
    {
        return Err(
            GatewayError::unauthorized("NAccount JWK failed RSA signature policy")
                .with_code("naccount_id_token_invalid"),
        );
    }
    let decode_component = |field: &str| {
        let encoded = key[field].as_str().ok_or_else(|| {
            GatewayError::unauthorized("Missing RSA JWK component")
                .with_code("naccount_id_token_invalid")
        })?;
        URL_SAFE_NO_PAD.decode(encoded).map_err(|_| {
            GatewayError::unauthorized("Invalid RSA JWK base64url component")
                .with_code("naccount_id_token_invalid")
        })
    };
    let n = decode_component("n")?;
    let e = decode_component("e")?;
    if !(256..=1024).contains(&n.len())
        || n.first().is_none_or(|msb| *msb < 0x80)
        || e.is_empty()
        || e.len() > 5
        || e[0] == 0
    {
        return Err(
            GatewayError::unauthorized("NAccount RSA key parameters out of range")
                .with_code("naccount_id_token_invalid"),
        );
    }
    Ok((n, e))
}

pub(super) fn verify_id_token(
    expected_issuer: &str,
    expected_client_id: &str,
    token: &str,
    jwks: &Value,
    now: u64,
) -> Result<VerifiedIdToken, GatewayError> {
    let kid = extract_jwt_kid(token)?;
    let (n, e) = select_rsa_key(jwks, &kid)?;
    let (signing_input, sig_b64) = token.rsplit_once('.').ok_or_else(|| {
        GatewayError::unauthorized("Malformed NAccount ID token")
            .with_code("naccount_id_token_invalid")
    })?;
    let signature = URL_SAFE_NO_PAD.decode(sig_b64).map_err(|_| {
        GatewayError::unauthorized("Malformed NAccount ID token signature")
            .with_code("naccount_id_token_invalid")
    })?;
    RsaPublicKeyComponents { n: &n, e: &e }
        .verify(
            &RSA_PKCS1_2048_8192_SHA256,
            signing_input.as_bytes(),
            &signature,
        )
        .map_err(|_| {
            GatewayError::unauthorized("NAccount ID token signature verification failed")
                .with_code("naccount_id_token_invalid")
        })?;

    let payload_b64 = signing_input
        .split_once('.')
        .map(|(_, body)| body)
        .ok_or_else(|| {
            GatewayError::unauthorized("Malformed NAccount ID token")
                .with_code("naccount_id_token_invalid")
        })?;
    let claims = decode_jwt_json(payload_b64)?;

    if claims["iss"].as_str() != Some(expected_issuer) {
        return Err(
            GatewayError::unauthorized("NAccount ID token issuer mismatch")
                .with_code("naccount_id_token_invalid"),
        );
    }
    let subject = claims["sub"]
        .as_str()
        .map(str::trim)
        .filter(|sub| clean_claim_atom(sub, 200))
        .ok_or_else(|| {
            GatewayError::unauthorized("NAccount ID token subject missing")
                .with_code("naccount_id_token_invalid")
        })?;

    let aud = &claims["aud"];
    let aud_ok = aud.as_str() == Some(expected_client_id)
        || aud.as_array().is_some_and(|list| {
            !list.is_empty()
                && list.len() <= 16
                && list.iter().all(Value::is_string)
                && list
                    .iter()
                    .any(|item| item.as_str() == Some(expected_client_id))
        });
    if !aud_ok
        || claims
            .get("azp")
            .filter(|v| !v.is_null())
            .is_some_and(|v| v.as_str() != Some(expected_client_id))
    {
        return Err(
            GatewayError::unauthorized("NAccount ID token audience mismatch")
                .with_code("naccount_id_token_invalid"),
        );
    }

    let exp = claims["exp"].as_u64().ok_or_else(|| {
        GatewayError::unauthorized("NAccount ID token missing exp")
            .with_code("naccount_id_token_invalid")
    })?;
    let iat = claims["iat"].as_u64().ok_or_else(|| {
        GatewayError::unauthorized("NAccount ID token missing iat")
            .with_code("naccount_id_token_invalid")
    })?;
    let latest_allowed = now.saturating_add(CLOCK_SKEW_SECS);
    if exp.saturating_add(CLOCK_SKEW_SECS) <= now
        || iat > latest_allowed
        || exp <= iat
        || claims.get("nbf").filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_u64()
                .is_none_or(|nbf| nbf > latest_allowed || nbf >= exp)
        })
    {
        return Err(
            GatewayError::unauthorized("NAccount ID token expired or not yet valid")
                .with_code("naccount_id_token_invalid"),
        );
    }

    let display_name = claims["nickname"]
        .as_str()
        .or_else(|| claims["name"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect());

    Ok(VerifiedIdToken {
        issuer: expected_issuer.to_owned(),
        subject: subject.to_owned(),
        display_name,
    })
}
