use super::*;

#[test]
fn entitlement_pool_whole_provider_disables_and_model_rules_enforce_isolation() {
    let yaml = r#"
providers:
  - id: anthropic-pool
    preset: anthropic
    base_url: "https://api.anthropic.com"
    credentials:
      - id: ant-1
        api_key: "k-ant-1"
        supported_models: [claude-opus-4-1, claude-sonnet-4-5]
      - id: ant-2
        api_key: "k-ant-2"
        supported_models: [claude-opus-4-1, claude-sonnet-4-5]
      - id: ant-3
        api_key: "k-ant-3"
        supported_models: [claude-opus-4-1, claude-sonnet-4-5]
  - id: bedrock-pool
    preset: anthropic
    base_url: "https://bedrock.example.com"
    credentials:
      - id: bdr-1
        api_key: "k-bdr-1"
        supported_models: [claude-opus-4-1, claude-sonnet-4-5]
  - id: openrouter-pool
    preset: openai
    base_url: "https://openrouter.example.com/v1"
    credentials:
      - id: or-1
        api_key: "k-or-1"
        supported_models: [claude-opus-4-1, claude-sonnet-4-5]

model_routes:
  - pattern: "claude-*"
    provider_ids: [anthropic-pool, bedrock-pool, openrouter-pool]
    priority: 10

account_groups:
  - id: vip
    name: VIP 旗舰池
    billing_multiplier: 1.2
    provider_ids: [anthropic-pool, bedrock-pool, openrouter-pool]
    excluded_credential_ids: [ant-3]
    disabled_credential_ids: [ant-2]
    disabled_models: []
    model_rules:
      claude-opus-4-1:
        disabled_provider_ids: [openrouter-pool]
        disabled_credential_ids: [bdr-1]
  - id: sonnet-only
    name: 标准池
    provider_ids: [bedrock-pool]
    disabled_models: [claude-opus-4-1]
"#;

    let store = make_store_from_yaml(yaml);
    let snapshot = store.snapshot();

    // 1. Whole-provider binding expands accounts minus `excluded_credential_ids` (ant-3 falls back to default).
    let inventory = snapshot.account_group_inventory();
    let default_group = inventory
        .account_groups
        .iter()
        .find(|g| g.id == "default")
        .expect("default group");
    assert_eq!(default_group.provider_credential_ids, vec!["ant-3"]);

    // 2. For claude-sonnet-4-5 in `vip`:
    // - ant-3 is excluded, ant-2 is disabled in pool -> only ant-1, bdr-1, or-1 are eligible!
    let sonnet_candidates = snapshot
        .resolve_candidates_for_account_group(Some("claude-sonnet-4-5"), Some("vip"))
        .expect("vip sonnet");
    let sonnet_creds: HashSet<_> = sonnet_candidates
        .iter()
        .map(candidate_account_group_member_id)
        .collect();
    assert_eq!(
        sonnet_creds,
        HashSet::from(["ant-1".to_string(), "bdr-1".to_string(), "or-1".to_string(),])
    );

    // 3. For claude-opus-4-1 in `vip`:
    // model_rules additionally disables provider `openrouter-pool` and account `bdr-1`, leaving ONLY `ant-1`!
    let opus_candidates = snapshot
        .resolve_candidates_for_account_group(Some("claude-opus-4-1"), Some("vip"))
        .expect("vip opus");
    let opus_creds: Vec<_> = opus_candidates
        .iter()
        .map(candidate_account_group_member_id)
        .collect();
    assert_eq!(opus_creds, vec!["ant-1".to_string()]);

    // 4. `sonnet-only` disables `claude-opus-4-1` via `disabled_models` even though `bdr-1` supports it.
    let blocked_opus = snapshot
        .resolve_candidates_for_account_group(Some("claude-opus-4-1"), Some("sonnet-only"))
        .expect("sonnet-only group exists");
    assert!(blocked_opus.is_empty());

    let sonnet_only_constraint = snapshot.access_key_group_constraint(&["sonnet-only".to_string()]);
    assert!(!snapshot.has_authorized_model(Some("claude-opus-4-1"), &sonnet_only_constraint));
    assert!(snapshot.has_authorized_model(Some("claude-sonnet-4-5"), &sonnet_only_constraint));
    assert!(!snapshot.has_admitted_candidate(
        "claude-opus-4-1",
        Some(&sonnet_only_constraint),
        None,
        &|_, _, _| true,
    ));
    assert!(snapshot.has_admitted_candidate(
        "claude-sonnet-4-5",
        Some(&sonnet_only_constraint),
        None,
        &|_, _, _| true,
    ));
}

#[test]
fn entitlement_pool_disabled_provider_blocks_pool_in_group_only() {
    let yaml = r#"
providers:
  - id: p1
    preset: openai
    base_url: "https://p1.example.com/v1"
    credentials:
      - id: c1
        api_key: "k1"
        supported_models: [gpt-5]
  - id: p2
    preset: openai
    base_url: "https://p2.example.com/v1"
    credentials:
      - id: c2
        api_key: "k2"
        supported_models: [gpt-5]

model_routes:
  - pattern: "gpt-*"
    provider_ids: [p1, p2]

account_groups:
  - id: g1
    name: Pool One
    provider_ids: [p1, p2]
    disabled_provider_ids: [p1]
"#;
    let store = make_store_from_yaml(yaml);
    let snapshot = store.snapshot();
    let candidates = snapshot
        .resolve_candidates_for_account_group(Some("gpt-5"), Some("g1"))
        .expect("g1");
    let creds: Vec<_> = candidates
        .iter()
        .map(candidate_account_group_member_id)
        .collect();
    assert_eq!(creds, vec!["c2".to_string()]);

    // Disabled provider in g1 still counts as assigned to g1, so c1 does not leak into default.
    let default_candidates = snapshot
        .resolve_candidates_for_account_group(Some("gpt-5"), Some("default"))
        .expect("default");
    assert!(default_candidates.is_empty());
}
