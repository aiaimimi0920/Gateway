//! Read only exact first-hop declarations. Never resolve a candidate (which could
//! rotate credentials), inspect fallback accounts or promote a catalog ID.
use super::*;
use crate::protocol::chatgpt::codex_client::{
    catalog::capabilities::{Capabilities, ASTRA, PUBLIC_ULTRAFAST},
    BASE_URL,
};
use crate::routing::candidate::ProviderAccountPayload;
use crate::upstream::client::UpstreamClient;

pub(crate) mod hosted;

// An indexed entry without server capabilities represents only the desktop loop.
pub(in crate::routing::config) type Index =
    HashMap<String, Vec<(usize, Option<usize>, Option<Capabilities>)>>;

fn desktop_relay(payload: &ProviderAccountPayload) -> bool {
    payload.request_client_profile
        == Some(crate::protocol::request_profile::RequestClientProfile::CodexCli)
        && !payload.api_key.trim().is_empty()
        && UpstreamClient::codex_responses_transport(payload, ASTRA, Some(ASTRA))
        && crate::protocol::call_flow::prepare(payload)
            .is_ok_and(|flow| flow.executor == "direct_http")
}

fn official(preset: Option<&str>, payload: &ProviderAccountPayload) -> bool {
    let base = payload.base_url.trim_end_matches('/');
    let trusted = match preset {
        Some("chatgpt-codex-oauth-official-api" | "codex") => base == BASE_URL,
        Some("openai") => base == "https://api.openai.com/v1",
        _ => false,
    };
    trusted
        && cfg!(feature = "family-openai-compatible-official-api")
        && matches!(payload.auth_mode.as_deref(), None | Some("bearer"))
        && crate::upstream::common::responses_path(payload) == "/responses"
        && UpstreamClient::codex_responses_transport(payload, ASTRA, None)
        && crate::protocol::call_flow::prepare(payload).is_ok_and(|f| {
            f.executor == "direct_http"
                && UpstreamClient::codex_responses_transport(&f.payload, ASTRA, None)
        })
}

fn account(payload: &ProviderAccountPayload) -> Option<&str> {
    payload
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("chatgpt-account-id"))
        .map(|(_, v)| v.as_str())
}

impl RouteConfigSnapshot {
    // Desktop drives the loop itself with effort=disabled. An authorized Codex
    // relay may carry this wire shape without advertising a server-side mode.
    // Never use this path for a stale/invalid catalog or a changed destination.
    pub(crate) fn allows_desktop_loop(
        &self,
        candidate: &crate::routing::candidate::RouteCandidate,
        payload: &ProviderAccountPayload,
    ) -> bool {
        use crate::protocol::request_profile::RequestClientProfile::CodexCli;
        let original = &candidate.payload;
        if original.credential_id != payload.credential_id
            || original.base_url != payload.base_url
            || account(original) != account(payload)
            || original.responses_path != payload.responses_path
            || !UpstreamClient::codex_responses_transport(original, ASTRA, Some(ASTRA))
        {
            return false;
        }
        let id = &candidate.provider_account_id;
        if let Some(p) = self.provider(id) {
            if p.model_map.contains_key(ASTRA) || p.model_map_targets.contains_key(ASTRA) {
                return false;
            }
            let mut providers = self.document().providers.iter().filter(|p| &p.id == id);
            let Some(provider) = providers.next() else {
                return false;
            };
            if providers.next().is_some() {
                return false;
            }
            if let Some(credential) = payload.credential_id.as_ref() {
                let mut rows = provider
                    .credentials
                    .iter()
                    .filter(|c| c.id.as_ref() == Some(credential));
                if !rows.next().is_some_and(|c| c.codex_catalog.is_none()) || rows.next().is_some()
                {
                    return false;
                }
            } else if !p.uses_provider_default_account() {
                return false;
            }
        } else if candidate.provider_credential_id.is_none()
            || candidate.provider_credential_id != payload.credential_id
        {
            return false;
        }
        (original.request_client_profile == Some(CodexCli)
            && payload.request_client_profile == Some(CodexCli))
            || official(Some("codex"), payload)
    }

    // Store only positions and normalized public metadata. A successful configuration
    // swap gets a new index; a failed or cancelled dry run cannot touch this one.
    fn codex_index(&self) -> Index {
        let mut index = HashMap::<String, Vec<_>>::new();
        for (pi, provider) in self.document().providers.iter().enumerate() {
            let Some(p) = self
                .compiled()
                .providers
                .get(pi)
                .filter(|p| p.id == provider.id)
            else {
                continue;
            };
            let preset = provider.preset.as_deref();
            if preset == Some("openai")
                && p.uses_provider_default_account()
                && official(preset, &p.payload)
            {
                for model in PUBLIC_ULTRAFAST {
                    if p.supports_exact_model(model)
                        && UpstreamClient::codex_responses_transport(&p.payload, model, Some(model))
                    {
                        index.entry(model.into()).or_default().push((
                            pi,
                            None,
                            Capabilities::public_speed(model),
                        ));
                    }
                }
            }
            if p.uses_provider_default_account()
                && p.supports_exact_model(ASTRA)
                && (official(preset, &p.payload) || desktop_relay(&p.payload))
            {
                index.entry(ASTRA.into()).or_default().push((
                    pi,
                    None,
                    official(preset, &p.payload).then(|| Capabilities::astra_fallback(preset)),
                ));
            }
            for (ci, credential) in provider.credentials.iter().enumerate() {
                let Some(c) = p
                    .credential_pool
                    .get(ci)
                    .filter(|c| credential.id.as_ref() == Some(&c.id))
                else {
                    continue;
                };
                if !official(preset, &c.payload) {
                    if credential.codex_catalog.is_none()
                        && (p.supports_exact_model(ASTRA) || c.supports_exact_model(ASTRA))
                        && desktop_relay(&c.payload)
                    {
                        index
                            .entry(ASTRA.into())
                            .or_default()
                            .push((pi, Some(ci), None));
                    }
                    continue;
                }
                let catalog = credential.codex_catalog.as_ref();
                if preset == Some("openai") && catalog.is_none() {
                    for model in PUBLIC_ULTRAFAST {
                        if (p.supports_exact_model(model) || c.supports_exact_model(model))
                            && candidates::credential_supports_model(c, Some(model), Some(model))
                            && UpstreamClient::codex_responses_transport(
                                &c.payload,
                                model,
                                Some(model),
                            )
                        {
                            index.entry(model.into()).or_default().push((
                                pi,
                                Some(ci),
                                Capabilities::public_speed(model),
                            ));
                        }
                    }
                }
                if let Some(catalog) = catalog {
                    if !catalog.matches(preset, &c.payload) {
                        continue;
                    }
                    for (slug, caps) in &catalog.models {
                        index.entry(slug.clone()).or_default().push((
                            pi,
                            Some(ci),
                            Some(caps.clone().with_official_defaults(slug)),
                        ));
                    }
                }
                if catalog.is_none_or(|c| !c.models.contains_key(ASTRA))
                    && (p.supports_exact_model(ASTRA) || c.supports_exact_model(ASTRA))
                    && candidates::credential_supports_model(c, Some(ASTRA), Some(ASTRA))
                {
                    index.entry(ASTRA.into()).or_default().push((
                        pi,
                        Some(ci),
                        Some(Capabilities::astra_fallback(preset)),
                    ));
                }
            }
        }
        index
    }

    // Only called for mode requests, after normal authorization and protocol selection.
    pub(crate) fn codex_mode_declaration(
        &self,
        provider: &str,
        payload: &ProviderAccountPayload,
        model: &str,
    ) -> Option<&Capabilities> {
        let (pi, caps) = self.indexed_codex_declaration(provider, payload, model)?;
        official(self.document().providers[pi].preset.as_deref(), payload).then_some(caps)
    }

    pub(crate) fn indexed_codex_declaration(
        &self,
        provider: &str,
        payload: &ProviderAccountPayload,
        model: &str,
    ) -> Option<(usize, &Capabilities)> {
        let entries = self
            .codex_capabilities
            .get_or_init(|| self.codex_index())
            .get(model)?;
        let mut matches = entries.iter().filter_map(|(pi, ci, caps)| {
            let caps = caps.as_ref()?;
            let p = &self.compiled().providers[*pi];
            if p.id != provider {
                return None;
            }
            let original = match ci {
                Some(i) => &p.credential_pool[*i].payload,
                None => &p.payload,
            };
            (original.credential_id == payload.credential_id
                && original.base_url == payload.base_url
                && account(original) == account(payload))
            .then_some((*pi, caps))
        });
        let caps = matches.next()?;
        matches.next().is_none().then_some(caps)
    }

    pub(crate) fn codex_declarations(
        &self,
        model: &str,
        constraint: Option<&RouteAccountGroupConstraint>,
        providers: Option<&[String]>,
        admit: &dyn Fn(&str, &str, &str) -> bool,
    ) -> (Vec<&Capabilities>, bool) {
        let Some(entries) = self
            .codex_capabilities
            .get_or_init(|| self.codex_index())
            .get(model)
        else {
            return (Vec::new(), false);
        };
        let guard = self.compiled();
        let allowed = constraint.and_then(|g| g.allowed_accounts_for_model(guard, Some(model)));
        let accounts = allowed.as_deref();
        let available = guard
            .providers
            .iter()
            .filter(|p| {
                guard.model_pool.allows(model, &p.id)
                    && providers.is_none_or(|ids| ids.contains(&p.id))
                    && provider_available(p, model, accounts, Some(admit))
            })
            .map(|p| p.id.as_str())
            .collect();
        let active = active_providers_at_hop(guard, model, &available, accounts.is_some());
        let mut desktop = false;
        let rows = entries
            .iter()
            .filter_map(|&(pi, ci, ref caps)| {
                let p = &guard.providers[pi];
                if !active.iter().any(|a| std::ptr::eq(*a, p))
                    || p.model_map.contains_key(model)
                    || p.model_map_targets.contains_key(model)
                {
                    return None;
                }
                let Some(ci) = ci else {
                    return (!p.has_pool_target(model)
                        || p.native_spelling(model, None) == Some(model))
                    .then_some(caps);
                };
                let c = &p.credential_pool[ci];
                if !c.enabled
                    || c.discovery_required
                    || !p.credential_pool_auth_policy.allows(c)
                    || c.refresh_config
                        .as_ref()
                        .is_some_and(|r| !r.is_routing_active())
                    || accounts.is_some_and(|ids| !ids.contains(&c.id))
                    || !candidates::credential_supports_model(c, Some(model), Some(model))
                    || (p.has_pool_target(model)
                        && p.native_spelling(model, Some(c)) != Some(model))
                    || !admit(&p.id, &c.id, model)
                {
                    return None;
                }
                Some(caps)
            })
            .filter_map(|caps| {
                desktop |= caps.is_none();
                caps.as_ref()
            })
            .collect();
        (rows, desktop)
    }
}
