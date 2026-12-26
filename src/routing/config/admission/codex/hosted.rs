//! PostgreSQL has concrete credentials, not route-document preset indices. Bind a
//! declaration to the original destination before protocol selection or refresh.
use super::*;
use crate::protocol::chatgpt::codex_client::catalog::capabilities::Snapshot;
use crate::protocol::request_profile::RequestClientProfile::CodexCli;
use crate::routing::candidate::RouteCandidate;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Default)]
pub(crate) struct HostedAstra(std::collections::BTreeMap<String, Binding>);

#[derive(Clone)]
struct Binding {
    provider: String,
    base: String,
    account: Option<String>,
    path: Option<String>,
    needs_catalog: bool,
    caps: Option<Capabilities>,
    desktop: bool,
}

impl std::fmt::Debug for HostedAstra {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostedAstra")
            .field("count", &self.0.len())
            .finish()
    }
}

fn native(payload: &ProviderAccountPayload, raw: &Value) -> Option<Capabilities> {
    let preset = if official(Some("codex"), payload) {
        "codex"
    } else if official(Some("openai"), payload) {
        "openai"
    } else {
        return None;
    };
    // A directory belongs to the credential, never to a deep-merged account.
    match (raw.get("codex_catalog"), raw.get("codexCatalog")) {
        (None, None) => (),
        (Some(value), None) | (None, Some(value)) => {
            let mut saved = Snapshot::deserialize(value).ok()?;
            if !saved.matches(Some(preset), payload) {
                return None;
            }
            if let Some(caps) = saved.models.remove(ASTRA) {
                return Some(caps.with_official_defaults(ASTRA));
            }
        }
        _ => return None,
    }
    Some(Capabilities::astra_fallback(Some(preset)))
}

impl HostedAstra {
    pub(crate) fn record(
        &mut self,
        provider: &str,
        id: &str,
        raw: &Value,
        payload: &ProviderAccountPayload,
    ) {
        if id.is_empty() || payload.credential_id.as_deref() != Some(id) || self.0.contains_key(id)
        {
            return;
        }
        let valid = !payload.api_key.trim().is_empty()
            && payload
                .headers
                .keys()
                .filter(|k| k.eq_ignore_ascii_case("Chatgpt-Account-Id"))
                .count()
                <= 1
            && UpstreamClient::codex_responses_transport(payload, ASTRA, Some(ASTRA));
        let caps = valid.then(|| native(payload, raw)).flatten();
        let desktop = valid
            && (desktop_relay(payload) || official(Some("codex"), payload))
            && raw.get("codex_catalog").is_none()
            && raw.get("codexCatalog").is_none();
        self.0.insert(
            id.into(),
            Binding {
                provider: provider.into(),
                base: payload.base_url.clone(),
                account: account(payload).map(str::to_owned),
                path: payload.responses_path.clone(),
                needs_catalog: payload.default_model.is_none() && caps.is_some(),
                caps,
                desktop,
            },
        );
    }

    pub(crate) fn providers_requiring_catalog(&self) -> Vec<&str> {
        self.0
            .values()
            .filter(|b| b.needs_catalog)
            .map(|b| b.provider.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub(crate) fn require_listed_providers(&mut self, listed: &HashSet<String>) {
        for binding in self.0.values_mut() {
            if binding.needs_catalog && !listed.contains(&binding.provider) {
                binding.caps = None;
            }
        }
    }

    pub(crate) fn rows(
        &self,
        groups: Option<&RouteAccountGroupConstraint>,
    ) -> (Vec<&Capabilities>, bool) {
        let mut desktop = false;
        let rows = self
            .0
            .iter()
            .filter_map(|(id, binding)| {
                if groups.is_some_and(|g| !g.allows_account_id(id)) {
                    return None;
                }
                desktop |= binding.desktop && binding.caps.is_none();
                binding.caps.as_ref()
            })
            .collect();
        (rows, desktop)
    }

    // Some((None, _)) is an identified PG credential with no server mode grant. Do not
    // retry against a same-named YAML credential on a failed identity check.
    pub(crate) fn lookup(
        &self,
        c: &RouteCandidate,
        payload: &ProviderAccountPayload,
    ) -> Option<(Option<&Capabilities>, bool)> {
        let id = c.provider_credential_id.as_deref()?;
        let binding = self
            .0
            .get(id)
            .filter(|b| b.provider == c.provider_account_id)?;
        let matches = |p: &ProviderAccountPayload| {
            p.credential_id.as_deref() == Some(id)
                && p.base_url == binding.base
                && p.responses_path == binding.path
                && account(p) == binding.account.as_deref()
                && p.headers
                    .keys()
                    .filter(|k| k.eq_ignore_ascii_case("Chatgpt-Account-Id"))
                    .count()
                    <= 1
                && UpstreamClient::codex_responses_transport(p, ASTRA, Some(ASTRA))
        };
        if !matches(&c.payload) || !matches(payload) {
            return Some((None, false));
        }
        let caps = binding
            .caps
            .as_ref()
            .filter(|_| official(Some("codex"), payload) || official(Some("openai"), payload));
        Some((
            caps,
            binding.desktop
                && (payload.request_client_profile == Some(CodexCli)
                    || official(Some("codex"), payload)),
        ))
    }
}
