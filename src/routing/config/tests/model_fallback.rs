use super::*;
use crate::console::document::validate_route_document;

fn parse_doc(yaml: &str) -> RouteConfigYaml {
    serde_yaml::from_str(yaml).expect("parse route yaml")
}

#[test]
fn validation_rejects_self_and_multi_hop_and_alias_fallback_cycles_and_accepts_virtual_routes() {
    let valid_virtual = r#"
providers:
  - id: openai-main
    base_url: https://api.example.com/v1
    api_key: sk-test
    supported_models: [gpt-5.4]
model_routes:
  - pattern: gpt-6.1-sol
    provider_ids: []
    priority: 20
    fallback_model: gpt-5.4
"#;
    assert!(
        validate_route_document(parse_doc(valid_virtual)).is_ok(),
        "virtual fallback-only route should pass validation"
    );

    let self_loop = r#"
providers:
  - id: openai-main
    base_url: https://api.example.com/v1
    api_key: sk-test
model_routes:
  - pattern: gpt-6.1-sol
    provider_ids: [openai-main]
    fallback_model: gpt-6.1-sol
"#;
    let err = validate_route_document(parse_doc(self_loop)).unwrap_err();
    assert!(err
        .diagnostics
        .iter()
        .any(|d| d.code == "route_fallback_cycle"));

    let multi_hop = r#"
providers:
  - id: openai-main
    base_url: https://api.example.com/v1
    api_key: sk-test
model_routes:
  - pattern: gpt-6.1-sol
    provider_ids: [openai-main]
    fallback_model: gpt-5.4
  - pattern: gpt-5.4
    provider_ids: [openai-main]
    fallback_model: gpt-5.3-codex
  - pattern: gpt-5.3-codex
    provider_ids: [openai-main]
    fallback_model: gpt-6.1-sol
"#;
    let err = validate_route_document(parse_doc(multi_hop)).unwrap_err();
    assert!(err
        .diagnostics
        .iter()
        .any(|d| d.code == "route_fallback_cycle"));

    let alias_cycle = r#"
providers:
  - id: openai-main
    base_url: https://api.example.com/v1
    api_key: sk-test
aliases:
  sol-alias: gpt-6.1-sol
model_routes:
  - pattern: gpt-6.1-sol
    provider_ids: [openai-main]
    fallback_model: gpt-5.4
  - pattern: gpt-5.4
    provider_ids: [openai-main]
    fallback_model: sol-alias
"#;
    let err = validate_route_document(parse_doc(alias_cycle)).unwrap_err();
    assert!(err
        .diagnostics
        .iter()
        .any(|d| d.code == "route_fallback_cycle"));
}

#[test]
fn fallback_resolution_preserves_hop_order_authorizes_providers_and_respects_disabled_policies() {
    let yaml = r#"
providers:
  - id: p-sol
    base_url: https://sol.example.com/v1
    api_key: sk-sol
    supported_models: [gpt-6.1-sol]
  - id: p-54
    base_url: https://p54.example.com/v1
    api_key: sk-54
    supported_models: [gpt-5.4]
model_routes:
  - pattern: gpt-6.1-sol
    provider_ids: [p-sol]
    priority: 20
    fallback_model: gpt-5.4
  - pattern: gpt-off
    provider_ids: [p-sol]
    priority: 20
    enabled: false
    fallback_model: gpt-5.4
  - pattern: gpt-virtual
    provider_ids: []
    priority: 20
    fallback_model: gpt-5.4
account_groups:
  - id: pool-a
    name: Pool A
    provider_ids: [p-sol, p-54]
    disabled_models: [gpt-5.4]
  - id: pool-block-primary
    name: Pool Block Primary
    provider_ids: [p-sol, p-54]
    disabled_models: [gpt-6.1-sol]
"#;
    let store = make_store_from_yaml(yaml);
    let snapshot = store.snapshot();

    // 1. Primary + fallback hop order and explicit cross-provider fallback grant
    let res = snapshot.resolve_candidates_with_constraint(Some("gpt-6.1-sol"), None);
    assert_eq!(res.candidates.len(), 2);
    assert_eq!(res.candidates[0].provider_account_id, "p-sol");
    assert_eq!(
        res.candidates[0].upstream_model.as_deref(),
        Some("gpt-6.1-sol")
    );
    assert_eq!(res.candidates[0].model_fallback_hop, 0);
    assert_eq!(res.candidates[1].provider_account_id, "p-54");
    assert_eq!(res.candidates[1].upstream_model.as_deref(), Some("gpt-5.4"));
    assert_eq!(res.candidates[1].model_fallback_hop, 1);
    let explicit = res
        .explicit_provider_ids
        .expect("fallback chain grants explicit providers");
    assert!(explicit.contains(&"p-sol".to_string()));
    assert!(explicit.contains(&"p-54".to_string()));

    // 2. Virtual fallback-only model resolves and appears in /v1/models
    let virtual_cands = snapshot.resolve_candidates(Some("gpt-virtual"));
    assert_eq!(virtual_cands.len(), 1);
    assert_eq!(virtual_cands[0].provider_account_id, "p-54");
    assert_eq!(virtual_cands[0].upstream_model.as_deref(), Some("gpt-5.4"));
    assert_eq!(virtual_cands[0].model_fallback_hop, 1);
    let models = store.list_models();
    assert!(models.iter().any(|m| m.id == "gpt-virtual"));
    assert!(!models.iter().any(|m| m.id == "gpt-off"));

    // 3. Disabled route never falls through to fallback_model
    assert!(snapshot.resolve_candidates(Some("gpt-off")).is_empty());

    // 4. Entitlement pool disabling fallback target (`gpt-5.4`) blocks Hop 1
    let pool_a = snapshot.account_group_constraint(Some("pool-a")).unwrap();
    let pool_a_cands = snapshot
        .resolve_candidates_with_constraint(Some("gpt-6.1-sol"), Some(&pool_a))
        .candidates;
    assert_eq!(pool_a_cands.len(), 1);
    assert_eq!(pool_a_cands[0].provider_account_id, "p-sol");

    // 5. Entitlement pool disabling requested model (`gpt-6.1-sol`) rejects immediately
    let pool_block = snapshot
        .account_group_constraint(Some("pool-block-primary"))
        .unwrap();
    let blocked_cands = snapshot
        .resolve_candidates_with_constraint(Some("gpt-6.1-sol"), Some(&pool_block))
        .candidates;
    assert!(blocked_cands.is_empty());
}

#[test]
fn runtime_visited_set_and_hop_cap_prevent_infinite_loops_on_unvalidated_documents() {
    // Even if a cyclic YAML bypassed console validation (e.g. raw file load),
    // runtime candidate resolution and model listing must terminate cleanly.
    let cyclic_yaml = r#"
providers:
  - id: p-1
    base_url: https://p1.example.com/v1
    api_key: sk-1
    supported_models: [m-a]
model_routes:
  - pattern: m-a
    provider_ids: []
    fallback_model: m-b
  - pattern: m-b
    provider_ids: []
    fallback_model: m-a
  - pattern: hop-0
    provider_ids: []
    fallback_model: hop-1
  - pattern: hop-1
    provider_ids: []
    fallback_model: hop-2
  - pattern: hop-2
    provider_ids: []
    fallback_model: hop-3
  - pattern: hop-3
    provider_ids: []
    fallback_model: hop-4
  - pattern: hop-4
    provider_ids: []
    fallback_model: hop-5
  - pattern: hop-5
    provider_ids: [p-1]
"#;
    let store = make_store_from_yaml(cyclic_yaml);
    assert!(store.resolve_candidates(Some("m-a")).is_empty());
    // 5th hop exceeds MAX_MODEL_FALLBACK_HOPS (4), so hop-0 stops at hop-4 cleanly.
    assert!(store.resolve_candidates(Some("hop-0")).is_empty());
    // hop-1 reaches hop-5 in exactly 4 hops, so it succeeds!
    let within_cap = store.resolve_candidates(Some("hop-1"));
    assert_eq!(within_cap.len(), 1);
    assert_eq!(within_cap[0].model_fallback_hop, 4);
    let _ = store.list_models();
}
