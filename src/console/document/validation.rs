//! Document identity, cross-reference and alias diagnostics retain their stable order.

mod account_groups;
mod model_routes;
mod test_policies;
mod urls;

use super::{encode_pointer_segment, RouteConfigDiagnostics};
use crate::routing::config::{
    effective_credential_id, normalized_alias_conflicts, provider_default_account_id,
    RouteConfigYaml,
};
use std::collections::{HashMap, HashSet};
use urls::{
    provider_uses_websocket_transport, validate_http_url, validate_literal_http_url,
    validate_provider_url,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AccountIdentityKind {
    ProviderDefault,
    Credential,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct AccountIdentityOrigin {
    kind: AccountIdentityKind,
    provider_index: usize,
    credential_index: Option<usize>,
}

fn register_account_identity(
    account_ids: &mut HashMap<String, AccountIdentityOrigin>,
    account_id: String,
    origin: AccountIdentityOrigin,
    current_path: &str,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    match account_ids.entry(account_id.clone()) {
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(origin);
        }
        std::collections::hash_map::Entry::Occupied(entry) if entry.get().kind != origin.kind => {
            let first = entry.get();
            let first_path = match first.kind {
                AccountIdentityKind::ProviderDefault => {
                    format!(
                        "/providers/{}/id (provider default account)",
                        first.provider_index
                    )
                }
                AccountIdentityKind::Credential => format!(
                    "/providers/{}/credentials/{}/id",
                    first.provider_index,
                    first.credential_index.unwrap_or_default()
                ),
            };
            diagnostics.push_error(
                "account_identity_duplicate",
                format!("{current_path}/id"),
                format!("account identity '{account_id}' conflicts with {first_path}"),
            );
        }
        std::collections::hash_map::Entry::Occupied(_) => {}
    }
}

pub(super) fn collect_document_diagnostics(document: &RouteConfigYaml) -> RouteConfigDiagnostics {
    let mut diagnostics = RouteConfigDiagnostics::default();
    test_policies::validate(document, &mut diagnostics);
    let mut provider_ids = HashMap::<&str, usize>::new();
    let mut credential_ids = HashMap::<String, (usize, usize)>::new();
    let mut account_ids = HashMap::<String, AccountIdentityOrigin>::new();

    for (provider_index, provider) in document.providers.iter().enumerate() {
        let provider_path = format!("/providers/{provider_index}");
        if provider
            .max_concurrent_requests
            .is_some_and(|limit| !(1..=1000).contains(&limit))
        {
            diagnostics.push_error(
                "account_concurrency_limit_invalid",
                format!("{provider_path}/max_concurrent_requests"),
                "account concurrency limit must be between 1 and 1000",
            );
        }
        let normalized_provider_id = provider.id.trim();
        if let Err(message) =
            crate::credential_pool_automation::capacity::validate_pool_capacity(provider)
        {
            diagnostics.push_error(
                "provider_pool_capacity_invalid",
                format!("{provider_path}/pool_min_size"),
                message,
            );
        }
        if normalized_provider_id.is_empty() {
            diagnostics.push_error(
                "provider_id_empty",
                format!("{provider_path}/id"),
                "provider ID must not be empty",
            );
        } else if normalized_provider_id != provider.id {
            diagnostics.push_error(
                "provider_id_whitespace",
                format!("{provider_path}/id"),
                "provider ID must not have leading or trailing whitespace",
            );
        }
        if let Some(first_index) = provider_ids.insert(provider.id.as_str(), provider_index) {
            diagnostics.push_error(
                "provider_id_duplicate",
                format!("{provider_path}/id"),
                format!(
                    "provider ID '{}' duplicates /providers/{first_index}/id",
                    provider.id
                ),
            );
        }
        for (field, value) in [
            ("credential_storage_path", &provider.credential_storage_path),
            ("credential_archive_path", &provider.credential_archive_path),
        ] {
            if let Some(value) = value {
                if let Err(message) =
                    crate::credential_pool_automation::storage_paths::validate_storage_path(value)
                {
                    diagnostics.push_error(
                        "provider_credential_storage_path_invalid",
                        format!("{provider_path}/{field}"),
                        message,
                    );
                }
            }
        }
        for (field, connection) in [
            (
                "credential_storage_connection",
                &provider.credential_storage_connection,
            ),
            (
                "credential_archive_connection",
                &provider.credential_archive_connection,
            ),
        ] {
            if let Some(connection) = connection {
                if let Err(message) =
                    crate::credential_pool_storage::validate_connection(connection)
                {
                    diagnostics.push_error(
                        "provider_credential_storage_connection_invalid",
                        format!("{provider_path}/{field}"),
                        message,
                    );
                }
            }
        }
        let websocket_transport = provider_uses_websocket_transport(provider);
        // These pools may defer the target to their explicit accounts.
        if !((crate::routing::config::copilot::is_provider(provider)
            || crate::routing::config::cursor_remote::is_provider(provider))
            && provider.base_url.is_empty())
            && !(matches!(
                provider.preset.as_deref(),
                Some("qwen-official-api" | "cloudflare-workers-ai")
            ) && !provider.uses_provider_default_account()
                && provider.base_url.is_empty())
        {
            validate_provider_url(
                &provider.base_url,
                "provider_base_url_invalid",
                format!("{provider_path}/base_url"),
                websocket_transport,
                &mut diagnostics,
            );
        }
        if let Some(keepalive) = &provider.keepalive {
            validate_http_url(
                &keepalive.service_url,
                "provider_keepalive_url_invalid",
                format!("{provider_path}/keepalive/serviceUrl"),
                &mut diagnostics,
            );
        }

        if provider.uses_provider_default_account() {
            let default_account_id = provider_default_account_id(normalized_provider_id);
            register_account_identity(
                &mut account_ids,
                default_account_id,
                AccountIdentityOrigin {
                    kind: AccountIdentityKind::ProviderDefault,
                    provider_index,
                    credential_index: None,
                },
                &provider_path,
                &mut diagnostics,
            );
        }

        for (credential_index, credential) in provider.credentials.iter().enumerate() {
            let credential_path = format!("{provider_path}/credentials/{credential_index}");
            if credential
                .max_concurrent_requests
                .is_some_and(|limit| !(1..=1000).contains(&limit))
            {
                diagnostics.push_error(
                    "account_concurrency_limit_invalid",
                    format!("{credential_path}/max_concurrent_requests"),
                    "account concurrency limit must be between 1 and 1000",
                );
            }
            if let Some(raw_id) = credential.id.as_deref() {
                let normalized_id = raw_id.trim();
                if normalized_id.is_empty() {
                    diagnostics.push_error(
                        "credential_id_empty",
                        format!("{credential_path}/id"),
                        "credential ID must not be empty",
                    );
                } else if normalized_id != raw_id {
                    diagnostics.push_error(
                        "credential_id_whitespace",
                        format!("{credential_path}/id"),
                        "credential ID must not have leading or trailing whitespace",
                    );
                }
            }
            let credential_id =
                effective_credential_id(normalized_provider_id, credential_index, credential)
                    .trim()
                    .to_string();
            let duplicate_origin =
                credential_ids.insert(credential_id.clone(), (provider_index, credential_index));
            let credential_is_duplicate = duplicate_origin.is_some();
            if let Some((first_provider, first_credential)) = duplicate_origin {
                diagnostics.push_error(
                    "credential_id_duplicate",
                    format!("{credential_path}/id"),
                    format!(
                        "credential ID '{credential_id}' duplicates /providers/{first_provider}/credentials/{first_credential}/id"
                    ),
                );
            }
            if !credential_is_duplicate {
                register_account_identity(
                    &mut account_ids,
                    credential_id,
                    AccountIdentityOrigin {
                        kind: AccountIdentityKind::Credential,
                        provider_index,
                        credential_index: Some(credential_index),
                    },
                    &credential_path,
                    &mut diagnostics,
                );
            }
            if let Some(base_url) = &credential.base_url {
                validate_provider_url(
                    base_url,
                    "credential_base_url_invalid",
                    format!("{credential_path}/base_url"),
                    websocket_transport,
                    &mut diagnostics,
                );
            }
            if let Some(keepalive) = &credential.keepalive {
                validate_http_url(
                    &keepalive.service_url,
                    "credential_keepalive_url_invalid",
                    format!("{credential_path}/keepalive/serviceUrl"),
                    &mut diagnostics,
                );
            }
            if let Some(refresh_endpoint) = &credential.refresh_endpoint {
                validate_literal_http_url(
                    refresh_endpoint,
                    "credential_refresh_endpoint_invalid",
                    format!("{credential_path}/refresh_endpoint"),
                    &mut diagnostics,
                );
            }
            if let Some(expires_in_secs) = credential.token_expires_in_secs {
                if !crate::routing::config::token_expiry_supported(expires_in_secs) {
                    diagnostics.push_error(
                        "credential_token_expiry_invalid",
                        format!("{credential_path}/token_expires_in_secs"),
                        "token expiry cannot be represented safely by the runtime clock",
                    );
                }
            }
        }
    }

    let known_providers: HashSet<&str> = document
        .providers
        .iter()
        .map(|provider| provider.id.as_str())
        .collect();
    model_routes::validate_model_routes(
        &document.model_routes,
        &document.aliases,
        &known_providers,
        &mut diagnostics,
    );

    let known_account_set: HashSet<&str> = account_ids.keys().map(String::as_str).collect();
    account_groups::validate_account_groups(
        &document.account_groups,
        &known_providers,
        &known_account_set,
        &mut diagnostics,
    );

    collect_alias_diagnostics(&document.aliases, &mut diagnostics);
    for (_normalized, _first_key, second_key, targets) in
        normalized_alias_conflicts(&document.aliases)
    {
        diagnostics.push_error(
            "alias_normalized_collision",
            format!("/aliases/{}", encode_pointer_segment(&second_key)),
            format!("normalized alias key conflicts with another alias ({targets})"),
        );
    }
    diagnostics.sort();
    diagnostics
}

fn collect_alias_diagnostics(
    aliases: &HashMap<String, String>,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    let mut keys: Vec<&str> = aliases.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut reported = HashSet::<String>::new();
    let mut visited = HashSet::<String>::new();

    for start in keys {
        if visited.contains(start) {
            continue;
        }
        let mut positions = HashMap::<String, usize>::new();
        let mut chain = Vec::<String>::new();
        let mut current = start.to_string();
        while aliases.contains_key(&current) && !visited.contains(&current) {
            if let Some(position) = positions.get(&current).copied() {
                let mut cycle = chain[position..].to_vec();
                cycle.sort();
                let signature = cycle.join("\0");
                if reported.insert(signature) {
                    let alias = cycle.first().cloned().unwrap_or(current);
                    diagnostics.push_error(
                        "alias_cycle",
                        format!("/aliases/{}", encode_pointer_segment(&alias)),
                        format!("alias cycle includes {}", cycle.join(" -> ")),
                    );
                }
                break;
            }
            positions.insert(current.clone(), chain.len());
            chain.push(current.clone());
            let Some(next) = aliases.get(&current) else {
                break;
            };
            current = next.clone();
        }
        visited.extend(chain);
    }
}
