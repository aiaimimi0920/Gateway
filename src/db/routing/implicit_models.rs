//! Match the same account/model witnesses used by hosted discovery before building
//! implicit candidates. A credential without model hints is not a global wildcard.
use super::*;

#[derive(Default)]
pub(super) struct ImplicitModels {
    known: bool,
    targets: HashMap<String, Option<String>>,
}

impl ImplicitModels {
    pub(super) async fn load(
        pool: &PgPool,
        model: Option<&str>,
        endpoint: EndpointKind,
    ) -> Result<Self, GatewayError> {
        let Some(model) = model else {
            return Ok(Self::default());
        };
        let tool = match endpoint {
            EndpointKind::Search => Some("search"),
            EndpointKind::Fetch => Some("fetch"),
            _ => None,
        };
        let operation = tool.filter(|name| *name == model);
        // Preserve protocol bridging for text. Virtual tools instead require a
        // concrete capability on the requested operation, never a chat alias.
        let rows = sqlx::query_as::<_, (String, String, bool)>(
            "SELECT DISTINCT provider_account_id, coalesce(upstream_model, model_code), enabled
             FROM gateway_provider_capability_catalog
             WHERE ($3::text IS NULL OR endpoint_kind = $3)
               AND (($2::text IS NULL AND model_code = $1)
                 OR (endpoint_kind = $2 AND model_code LIKE ('%-' || $2)))",
        )
        .bind(model)
        .bind(operation)
        .bind(tool)
        .fetch_all(pool)
        .await
        .map_err(map_db_error)?;
        Ok(Self::from_rows(rows, operation))
    }

    fn from_rows(rows: Vec<(String, String, bool)>, operation: Option<&str>) -> Self {
        let mut result = Self {
            known: !rows.is_empty() || operation.is_some(),
            ..Self::default()
        };
        for (provider, target, enabled) in rows {
            if !enabled
                || target.trim().is_empty()
                || operation.is_some_and(|op| {
                    target
                        .rsplit_once('-')
                        .is_none_or(|(_, suffix)| suffix != op)
                })
            {
                continue;
            }
            // Conflicting cross-protocol targets must not depend on SQL row order.
            result
                .targets
                .entry(provider)
                .and_modify(|old| {
                    if old.as_ref() != Some(&target) {
                        *old = None;
                    }
                })
                .or_insert(Some(target));
        }
        result
    }

    pub(super) fn target(&self, provider: &str) -> Option<Option<String>> {
        if !self.known {
            // Older installations may have only provider payloads and no catalog.
            return Some(None);
        }
        self.targets.get(provider)?.clone().map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogued_model_excludes_unrelated_pools_and_keeps_exact_target() {
        let models = ImplicitModels::from_rows(
            vec![
                ("cohere".into(), "command-a".into(), true),
                ("disabled".into(), "command-a".into(), false),
                ("ambiguous".into(), "one".into(), true),
                ("ambiguous".into(), "two".into(), true),
            ],
            None,
        );
        assert_eq!(models.target("cohere"), Some(Some("command-a".into())));
        for id in ["wildcard", "disabled", "ambiguous"] {
            assert_eq!(models.target(id), None);
        }
        assert_eq!(ImplicitModels::default().target("legacy"), Some(None));
    }

    #[test]
    fn virtual_search_requires_concrete_search_and_credential_permission() {
        let models = ImplicitModels::from_rows(
            vec![
                ("exa".into(), "exa-search".into(), true),
                ("fetch-only".into(), "exa-fetch".into(), true),
            ],
            Some("search"),
        );
        let target = models.target("exa").unwrap();
        assert_eq!(target.as_deref(), Some("exa-search"));
        assert!(models.target("fetch-only").is_none());
        assert!(ImplicitModels::from_rows(vec![], Some("search"))
            .target("chat")
            .is_none());
        for (allowed, expected) in [("exa-search", true), ("exa-fetch", false)] {
            assert_eq!(
                credential_payload_supports_model(
                    &serde_json::json!({"supported_models":[allowed], "explicit_model_selection":true, "default_model":"exa-search"}),
                    Some("search"),
                    target.as_deref()
                ),
                expected
            );
        }
    }
}
