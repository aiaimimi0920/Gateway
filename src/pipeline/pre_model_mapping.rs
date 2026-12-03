//! Pre-route 1-to-1 model replacement owned by the caller's entitlement pool.
//!
//! When an entitlement pool enables `pre_model_mapping_enabled` and defines a
//! mapping `A -> B`, requests authenticated under that pool replace inbound
//! model `A` with `B` once before audit, route resolution, billing, and send.

use super::PipelineContext;
use crate::{access_store::AccessStore, error::GatewayError, state::AppState};
use serde_json::Value;

pub(crate) async fn apply(ctx: &mut PipelineContext, state: &AppState) -> Result<(), GatewayError> {
    if ctx.pre_model_mapping_checked {
        return Ok(());
    }
    ctx.pre_model_mapping_checked = true;

    let Some(current_model) = ctx
        .canonical_req
        .requested_model
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
    else {
        return Ok(());
    };

    let key_group_ids = match ctx
        .session
        .as_ref()
        .and_then(|session| session.access_key_id.as_deref())
    {
        Some(access_key_id) => {
            let metadata = AccessStore(state).metadata(access_key_id).await?;
            crate::access_key_groups::group_ids(metadata.as_ref())?
        }
        None => None,
    };

    let snapshot = state.route_config.snapshot();
    let Some(mapped_model) = snapshot.resolve_pre_mapped_model(
        ctx.account_group_id.as_deref(),
        key_group_ids.as_deref(),
        &current_model,
    ) else {
        return Ok(());
    };

    ctx.pre_mapped_from_model = Some(current_model);
    ctx.canonical_req.requested_model = Some(mapped_model.clone());
    if let Some(obj) = ctx.canonical_req.raw_body.as_object_mut() {
        if obj.contains_key("model") {
            obj.insert("model".to_owned(), Value::String(mapped_model));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::routing::config::{AccountGroupYaml, RouteConfigStore, RouteConfigYaml};
    use std::collections::{BTreeMap, HashMap};

    #[test]
    fn pre_model_mapping_honors_enable_flag_group_precedence_and_non_recursive_replacement() {
        let mut default_map = BTreeMap::new();
        default_map.insert("gpt-4o-mini".into(), "cf-gpt-oss-120b".into());
        default_map.insert("cf-gpt-oss-120b".into(), "should-not-chain".into());

        let mut vip_map = BTreeMap::new();
        vip_map.insert("gpt-4o-mini".into(), "gpt-6.1-sol".into());

        let mut disabled_map = BTreeMap::new();
        disabled_map.insert("claude-sonnet".into(), "claude-opus".into());

        let store = RouteConfigStore::from_document(RouteConfigYaml {
            providers: vec![],
            model_routes: vec![],
            aliases: HashMap::new(),
            account_groups: vec![
                AccountGroupYaml {
                    id: "default".into(),
                    name: "default".into(),
                    enabled: Some(true),
                    pre_model_mapping_enabled: true,
                    pre_model_mappings: default_map,
                    ..Default::default()
                },
                AccountGroupYaml {
                    id: "vip".into(),
                    name: "VIP".into(),
                    enabled: Some(true),
                    pre_model_mapping_enabled: true,
                    pre_model_mappings: vip_map,
                    ..Default::default()
                },
                AccountGroupYaml {
                    id: "saved-but-off".into(),
                    name: "Off".into(),
                    enabled: Some(true),
                    pre_model_mapping_enabled: false,
                    pre_model_mappings: disabled_map,
                    ..Default::default()
                },
            ],
        })
        .unwrap();
        let snap = store.snapshot();

        // 1. Default group applies single-pass (never chains cf-gpt-oss-120b -> should-not-chain)
        assert_eq!(
            snap.resolve_pre_mapped_model(None, None, "gpt-4o-mini"),
            Some("cf-gpt-oss-120b".into())
        );

        // 2. Bound key uses bound group's rule in order, not default
        let bound_vip = vec!["saved-but-off".to_owned(), "vip".to_owned()];
        assert_eq!(
            snap.resolve_pre_mapped_model(None, Some(&bound_vip), "gpt-4o-mini"),
            Some("gpt-6.1-sol".into())
        );

        // 3. Saved but disabled mapping set does not rewrite
        assert_eq!(
            snap.resolve_pre_mapped_model(None, Some(&bound_vip), "claude-sonnet"),
            None
        );

        // 4. Empty bound group list denies fallback to default
        let empty: Vec<String> = vec![];
        assert_eq!(
            snap.resolve_pre_mapped_model(None, Some(&empty), "gpt-4o-mini"),
            None
        );
    }
}
