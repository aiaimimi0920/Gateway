//! PostgreSQL has concrete credentials, not route-document preset indices. Bind a
//! declaration to the original destination before protocol selection or refresh.
use super::*;
use crate::protocol::chatgpt::codex_client::catalog::capabilities::Snapshot;
use crate::protocol::request_profile::RequestClientProfile::CodexCli;
use crate::routing::candidate::RouteCandidate;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Default)]
pub(crate) struct HostedAstra {
    by_model: HashMap<String, std::collections::BTreeMap<String, Binding>>,
    pub(crate) database_routes: bool,
}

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
            .field("models", &self.by_model.len())
            .finish()
    }
}

fn native(payload: &ProviderAccountPayload, raw: &Value, model: &str) -> Option<Capabilities> {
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
            if let Some(caps) = saved.models.remove(model) {
                return Some(caps.with_official_defaults(model));
            }
        }
        _ => return None,
    }
    if model == ASTRA {
        Some(Capabilities::astra_fallback(Some(preset)))
    } else if preset == "openai" {
        Capabilities::public_speed(model)
    } else {
        None
    }
}

impl HostedAstra {
    pub(crate) fn record(
        &mut self,
        model: &str,
        provider: &str,
        id: &str,
        raw: &Value,
        payload: &ProviderAccountPayload,
    ) {
        if id.is_empty()
            || payload.credential_id.as_deref() != Some(id)
            || self.by_model.get(model).is_some_and(|m| m.contains_key(id))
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
            && UpstreamClient::codex_responses_transport(payload, model, Some(model));
        let caps = valid.then(|| native(payload, raw, model)).flatten();
        let desktop = model == ASTRA
            && valid
            && (desktop_relay(payload) || official(Some("codex"), payload))
            && raw.get("codex_catalog").is_none()
            && raw.get("codexCatalog").is_none();
        self.by_model.entry(model.to_owned()).or_default().insert(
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
        self.by_model
            .values()
            .flat_map(|m| m.values())
            .filter(|b| b.needs_catalog)
            .map(|b| b.provider.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub(crate) fn require_listed_providers(&mut self, listed: &HashSet<String>) {
        for binding in self.by_model.values_mut().flat_map(|m| m.values_mut()) {
            if binding.needs_catalog && !listed.contains(&binding.provider) {
                binding.caps = None;
            }
        }
    }

    pub(crate) fn rows(
        &self,
        model: &str,
        groups: Option<&RouteAccountGroupConstraint>,
    ) -> (Vec<&Capabilities>, bool) {
        let mut desktop = false;
        let rows = self
            .by_model
            .get(model)
            .into_iter()
            .flatten()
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
        model: &str,
        c: &RouteCandidate,
        payload: &ProviderAccountPayload,
    ) -> Option<(Option<&Capabilities>, bool)> {
        let missing = self.database_routes.then_some((None, false));
        let Some(id) = c.provider_credential_id.as_deref() else {
            return missing;
        };
        let Some(binding) = self.by_model.get(model).and_then(|m| m.get(id)) else {
            return missing;
        };
        if binding.provider != c.provider_account_id {
            return Some((None, false));
        }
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
                && UpstreamClient::codex_responses_transport(p, model, Some(model))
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
