//! Match the exact native spelling before RR, admission and protocol projection.
use super::*;

pub(super) fn declared(p: &CompiledProvider) -> impl Iterator<Item = &String> {
    p.supported_models
        .iter()
        .chain(p.credential_pool.iter().flat_map(|c| &c.supported_models))
}

impl CompiledProvider {
    pub(in crate::routing::config) fn native_spelling<'a>(
        &'a self,
        model: &str,
        credential: Option<&CompiledCredential>,
    ) -> Option<&'a str> {
        self.pool_targets
            .get(model)?
            .iter()
            .find(|target| match credential {
                Some(c)
                    if !c.supported_models.is_empty()
                        || c.explicit_model_selection
                        || c.discovery.is_some() =>
                {
                    c.supports_exact_model(target)
                }
                _ => self.supports_exact_model(target),
            })
            .map(String::as_str)
    }

    fn pool_choices<'a, 'b>(
        &'a self,
        model: &'b str,
        allowed: Option<&'b HashSet<String>>,
        admit: candidates::Admission<'b>,
    ) -> impl Iterator<Item = (&'a str, Option<&'a CompiledCredential>)> + 'b
    where
        'a: 'b,
    {
        let default = self.uses_provider_default_account().then_some(None);
        default
            .into_iter()
            .chain(self.credential_pool.iter().map(Some))
            .filter_map(move |cred| {
                let native = self.native_spelling(model, cred)?;
                let default_id;
                let (id, payload) = if let Some(c) = cred {
                    if !c.enabled
                        || c.discovery_required
                        || !self.credential_pool_auth_policy.allows(c)
                        || c.refresh_config
                            .as_ref()
                            .is_some_and(|r| !r.is_routing_active())
                    {
                        return None;
                    }
                    (c.id.as_str(), &c.payload)
                } else {
                    if !self.credential_pool_auth_policy.is_any() {
                        return None;
                    }
                    default_id = provider_default_account_id(&self.id);
                    (default_id.as_str(), &self.payload)
                };
                (allowed.is_none_or(|ids| ids.contains(id))
                    && crate::protocol::vercel_free::account_allows(payload, Some(native))
                    && candidates::admits(admit, &self.id, id, Some(native)))
                .then_some((native, cred))
            })
    }

    pub(in crate::routing::config) fn pool_available(
        &self,
        model: &str,
        allowed: Option<&HashSet<String>>,
        admit: candidates::Admission<'_>,
    ) -> bool {
        self.pool_choices(model, allowed, admit).next().is_some()
    }

    pub(in crate::routing::config) fn pool_payload(
        &self,
        model: &str,
        allowed: Option<&HashSet<String>>,
        admit: candidates::Admission<'_>,
        rotate: bool,
    ) -> Option<(String, ProviderAccountPayload)> {
        let choices: Vec<_> = self.pool_choices(model, allowed, admit).collect();
        if choices.is_empty() {
            return None;
        }
        let index = if rotate {
            self.credential_counter.fetch_add(1, Ordering::Relaxed)
        } else {
            self.credential_counter.load(Ordering::Relaxed)
        };
        let (native, cred) = choices[index % choices.len()];
        Some((
            native.to_owned(),
            cred.map_or_else(|| self.payload.clone(), apply_token_override),
        ))
    }
}
