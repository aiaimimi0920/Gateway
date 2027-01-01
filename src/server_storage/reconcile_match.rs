//! Verified identity matching and PG-to-document credential adoption for reconciliation.

use super::identity::{
    normalize_base_url, payload_secret_str, pg_credential_stable_identity, static_key_fingerprint,
};
use super::projection_payloads::{ProjectedCredential, ProjectedProvider};
use super::reconcile_models::{PgAccountLoaded, PgCredentialLoaded};
use crate::routing::config::{effective_credential_id, RouteConfigYaml};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

pub(super) fn match_provider(
    provider: &ProjectedProvider,
    links: &HashMap<String, String>,
    pg_accounts: &HashMap<String, &PgAccountLoaded>,
    pg_creds_by_account: &HashMap<String, Vec<&PgCredentialLoaded>>,
    overrides: &HashMap<String, String>,
) -> (Option<String>, String, Vec<String>) {
    if let Some(id) = overrides.get(&provider.route_provider_id) {
        if pg_accounts.contains_key(id) {
            return (Some(id.clone()), "explicit_override".into(), Vec::new());
        }
    }
    if let Some(id) = links.get(&provider.route_provider_id) {
        if pg_accounts.contains_key(id) {
            return (Some(id.clone()), "identity_link".into(), Vec::new());
        }
    }
    if pg_accounts.contains_key(&provider.route_provider_id) {
        return (
            Some(provider.route_provider_id.clone()),
            "exact_id".into(),
            Vec::new(),
        );
    }

    let yaml_identities: BTreeSet<&str> = provider
        .credentials
        .iter()
        .filter_map(|c| c.stable_identity_key.as_deref())
        .collect();
    if !yaml_identities.is_empty() {
        let mut matched = BTreeSet::new();
        for (acct_id, creds) in pg_creds_by_account {
            let Some(acct) = pg_accounts.get(acct_id) else {
                continue;
            };
            if acct.adapter != provider.adapter {
                continue;
            }
            for cred in creds {
                if let Some(ident) =
                    pg_credential_stable_identity(&cred.payload, cred.source_path.as_deref())
                {
                    if yaml_identities.contains(ident.as_str()) {
                        matched.insert(acct_id.clone());
                    }
                }
            }
        }
        if matched.len() == 1 {
            return (
                matched.into_iter().next(),
                "verified_credential_identity".into(),
                Vec::new(),
            );
        } else if matched.len() > 1 {
            return (
                None,
                "ambiguous_credential_identity".into(),
                matched.into_iter().collect(),
            );
        }
    }

    // A shared API origin is not an identity: adopting it also inherits its grants.
    let target_url = normalize_base_url(&provider.base_url);
    let account_key = static_key_fingerprint(
        Some(&provider.base_url),
        payload_secret_str(&provider.account_payload, &["api_key", "apiKey"]),
    );
    let keys: BTreeSet<&str> = provider
        .credentials
        .iter()
        .filter_map(|c| c.static_fingerprint.as_deref())
        .chain(account_key.as_deref())
        .collect();
    if !target_url.is_empty() && !keys.is_empty() {
        let matches: Vec<String> = pg_accounts
            .values()
            .filter(|row| row.adapter == provider.adapter)
            .filter(|row| {
                row.payload
                    .get("baseUrl")
                    .or_else(|| row.payload.get("base_url"))
                    .and_then(Value::as_str)
                    .map(normalize_base_url)
                    .as_deref()
                    == Some(target_url.as_str())
            })
            .filter(|row| {
                let credentials = pg_creds_by_account.get(&row.id).into_iter().flatten();
                std::iter::once(&row.payload)
                    .chain(credentials.map(|c| &c.payload))
                    .any(|payload| {
                        let base = payload_secret_str(payload, &["base_url", "baseUrl"])
                            .unwrap_or(&target_url);
                        static_key_fingerprint(
                            Some(base),
                            payload_secret_str(payload, &["api_key", "apiKey"]),
                        )
                        .is_some_and(|fp| keys.contains(fp.as_str()))
                    })
            })
            .map(|row| row.id.clone())
            .collect();
        if matches.len() == 1 {
            return (
                Some(matches[0].clone()),
                "verified_static_key".into(),
                Vec::new(),
            );
        } else if matches.len() > 1 {
            return (None, "ambiguous_static_key".into(), matches);
        }
    }

    (None, "new".into(), Vec::new())
}

pub(super) fn match_credential<'a>(
    route_provider_id: &str,
    cred: &ProjectedCredential,
    links: &HashMap<(String, String), String>,
    account_creds: &[&'a PgCredentialLoaded],
    override_id: Option<&String>,
) -> (Option<&'a PgCredentialLoaded>, String, Vec<String>) {
    if let Some(id) = override_id {
        if let Some(found) = account_creds.iter().copied().find(|c| &c.id == id) {
            return (Some(found), "explicit_override".into(), Vec::new());
        }
    }
    if let Some(pg_id) = links.get(&(
        route_provider_id.to_string(),
        cred.route_credential_id.clone(),
    )) {
        if let Some(found) = account_creds.iter().copied().find(|c| &c.id == pg_id) {
            return (Some(found), "identity_link".into(), Vec::new());
        }
    }
    if let Some(found) = account_creds
        .iter()
        .copied()
        .find(|c| c.id == cred.route_credential_id)
    {
        return (Some(found), "exact_id".into(), Vec::new());
    }
    if let Some(target_ident) = cred.stable_identity_key.as_deref() {
        let matches: Vec<&PgCredentialLoaded> = account_creds
            .iter()
            .copied()
            .filter(|row| {
                pg_credential_stable_identity(&row.payload, row.source_path.as_deref()).as_deref()
                    == Some(target_ident)
            })
            .collect();
        if matches.len() == 1 {
            return (
                Some(matches[0]),
                "verified_stable_identity".into(),
                Vec::new(),
            );
        } else if matches.len() > 1 {
            return (
                None,
                "ambiguous_stable_identity".into(),
                matches.into_iter().map(|c| c.id.clone()).collect(),
            );
        }
    }
    if let Some(target_fp) = cred.static_fingerprint.as_deref() {
        let matches: Vec<&PgCredentialLoaded> = account_creds
            .iter()
            .copied()
            .filter(|row| {
                let base = row
                    .payload
                    .get("baseUrl")
                    .or_else(|| row.payload.get("base_url"))
                    .and_then(Value::as_str);
                let key = row
                    .payload
                    .get("apiKey")
                    .or_else(|| row.payload.get("api_key"))
                    .and_then(Value::as_str);
                static_key_fingerprint(base, key).as_deref() == Some(target_fp)
            })
            .collect();
        if matches.len() == 1 {
            return (
                Some(matches[0]),
                "exact_secret_fingerprint".into(),
                Vec::new(),
            );
        }
    }
    (None, "new".into(), Vec::new())
}

pub(super) fn adopt_pg_credential_into_document(
    document: &mut RouteConfigYaml,
    route_provider_id: &str,
    route_credential_id: &str,
    pg_payload: &Value,
) {
    let Some(provider) = document
        .providers
        .iter_mut()
        .find(|p| p.id == route_provider_id)
    else {
        return;
    };
    for (idx, cred) in provider.credentials.iter_mut().enumerate() {
        if effective_credential_id(&provider.id, idx, cred) == route_credential_id {
            // Replace the whole authentication tuple. A missing refresh token must
            // not be resurrected from the losing side on the next projection.
            let field = |keys: &[&str]| payload_secret_str(pg_payload, keys).map(str::to_owned);
            cred.api_key = field(&["api_key", "apiKey"]);
            cred.refresh_token = field(&["refresh_token", "refreshToken"]);
            cred.auth_token = field(&["auth_token", "authToken"]);
            cred.expires_at = field(&["expires_at", "expiresAt"]);
            cred.accio_sgcookie = field(&["accio_sgcookie", "accioSgcookie"]);
            cred.headers
                .retain(|key, _| !key.eq_ignore_ascii_case("chatgpt-account-id"));
            if let Some(id) = super::identity::payload_header_ci(pg_payload, "chatgpt-account-id") {
                cred.headers.insert("chatgpt-account-id".into(), id);
            }
            break;
        }
    }
}
