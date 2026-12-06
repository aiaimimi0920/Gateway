use super::super::candidate::{ProviderAccountPayload, ProviderExecutionMode, RouteCandidate};
use super::*;
use std::collections::HashMap;

fn make_payload() -> ProviderAccountPayload {
    ProviderAccountPayload {
        call_flow: None,
        request_client_profile: None,
        discovered_protocols: Vec::new(),
        adapter: "openai_compatible".to_string(),
        base_url: "https://api.example.com".to_string(),
        api_key: "sk-test".to_string(),
        credential_id: None,
        expires_at: None,
        runtime_state_object_key: None,
        account_name: None,
        execution_mode: None,
        endpoint_execution_modes: None,
        default_model: None,
        headers: HashMap::new(),
        auth_mode: None,
        anthropic_version: None,
        beta_headers: None,
        auth_header_name: None,
        auth_token: None,
        responses_path: None,
        chat_completions_path: None,
        completions_path: None,
        embeddings_path: None,
        audio_transcriptions_path: None,
        audio_speech_path: None,
        messages_path: None,
        search_path: None,
        fetch_path: None,
        research_path: None,
        balance_path: None,
        search_query_field: None,
        fetch_urls_field: None,
        extra_body: None,
        session_auth: None,
        keepalive: None,
    }
}

fn make_candidate(id: &str, priority: i32, weight: i32) -> RouteCandidate {
    RouteCandidate {
        provider_account_id: id.to_string(),
        provider_credential_id: None,
        max_concurrent_requests: None,
        label: id.to_string(),
        payload: make_payload(),
        protocol_family: "openai".to_string(),
        protocol_profile: "openai".to_string(),
        supported_protocol_families: vec!["openai_chat".to_string()],
        adapter: "openai_compatible".to_string(),
        model_alias: None,
        upstream_model: None,
        model_fallback_hop: 0,
        resolved_execution_mode: ProviderExecutionMode::DirectHttp,
        priority,
        weight,
        failure_count: 0,
        cooldown_until: None,
        routing_score: None,
        routing_health_weight: None,
        routing_capacity_weight: None,
        routing_degraded: None,
        routing_breaker_open: None,
        routing_degradation_reasons: Vec::new(),
    }
}

#[test]
fn empty_candidates_returns_empty_queue() {
    let q = build_candidate_queue(&[], "priority_weighted", None, &HashMap::new(), None);
    assert!(q.is_empty());
}

#[test]
fn priority_weighted_sorts_by_effective_weight() {
    let candidates = vec![
        make_candidate("low", 1, 5),
        make_candidate("high", 1, 100),
        make_candidate("mid", 1, 50),
    ];
    let q = build_candidate_queue(
        &candidates,
        "priority_weighted",
        None,
        &HashMap::new(),
        None,
    );
    assert_eq!(q[0].provider_account_id, "high");
    assert_eq!(q[1].provider_account_id, "mid");
    assert_eq!(q[2].provider_account_id, "low");
}

#[test]
fn breaker_open_candidate_goes_to_end() {
    let candidates = vec![make_candidate("good", 1, 10), make_candidate("bad", 1, 100)];
    let mut snaps: HashMap<String, HealthSnapshot> = HashMap::new();
    snaps.insert(
        "bad".to_string(),
        HealthSnapshot {
            status: "active".to_string(),
            active_concurrency: 0,
            failure_count: 0,
            breaker_open: true,
            balance_status: None,
        },
    );
    let q = build_candidate_queue(&candidates, "priority_weighted", None, &snaps, None);
    assert_eq!(q[0].provider_account_id, "good");
    assert_eq!(q[1].provider_account_id, "bad");
}

#[test]
fn sticky_provider_is_promoted_to_front() {
    let candidates = vec![
        make_candidate("a", 1, 100),
        make_candidate("b", 1, 10),
        make_candidate("c", 1, 50),
    ];
    let q = build_candidate_queue(
        &candidates,
        "priority_weighted",
        Some("c"),
        &HashMap::new(),
        None,
    );
    assert_eq!(q[0].provider_account_id, "c");
}

#[test]
fn sticky_provider_already_first_no_change() {
    let candidates = vec![make_candidate("a", 1, 100), make_candidate("b", 1, 10)];
    let q = build_candidate_queue(
        &candidates,
        "priority_weighted",
        Some("a"),
        &HashMap::new(),
        None,
    );
    assert_eq!(q[0].provider_account_id, "a");
}

#[test]
fn round_robin_orders_by_priority_descending() {
    let candidates = vec![
        make_candidate("p1", 1, 10),
        make_candidate("p3", 3, 10),
        make_candidate("p2", 2, 10),
    ];
    let q = build_candidate_queue(&candidates, "round_robin", None, &HashMap::new(), None);
    assert_eq!(q[0].priority, 3);
    assert_eq!(q[1].priority, 2);
    assert_eq!(q[2].priority, 1);
}

#[test]
fn round_robin_rotates_equal_priority_candidates() {
    let candidates = vec![
        make_candidate("top", 10, 10),
        make_candidate("eq-a", 5, 10),
        make_candidate("eq-b", 5, 10),
        make_candidate("eq-c", 5, 10),
    ];
    let q1 = build_candidate_queue(&candidates, "round_robin", None, &HashMap::new(), None);
    for id in ["other-a", "other-b"] {
        let other = vec![make_candidate(id, 5, 10), make_candidate("other-c", 5, 10)];
        build_candidate_queue(&other, "round_robin", None, &HashMap::new(), None);
    }
    let q2 = build_candidate_queue(&candidates, "round_robin", None, &HashMap::new(), None);
    assert_eq!(q1[0].provider_account_id, "top");
    assert_eq!(q2[0].provider_account_id, "top");
    assert_ne!(q1[1].provider_account_id, q2[1].provider_account_id);
}

#[test]
fn random_returns_all_candidates() {
    let candidates = vec![
        make_candidate("a", 1, 10),
        make_candidate("b", 1, 10),
        make_candidate("c", 1, 10),
    ];
    let q = build_candidate_queue(&candidates, "random", None, &HashMap::new(), None);
    let mut ids: Vec<_> = q
        .iter()
        .map(|entry| entry.provider_account_id.as_str())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, ["a", "b", "c"]);
}

#[test]
fn single_candidate_queue_contains_that_candidate() {
    let candidates = vec![make_candidate("only", 1, 10)];
    let q = build_candidate_queue(
        &candidates,
        "priority_weighted",
        None,
        &HashMap::new(),
        None,
    );
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].provider_account_id, "only");
}

#[test]
fn cooldown_candidate_is_blocked_and_goes_to_end() {
    let mut cool = make_candidate("cool", 1, 100);
    cool.cooldown_until = Some("2099-01-01T00:00:00Z".to_string());
    let normal = make_candidate("norm", 1, 5);
    let candidates = vec![cool, normal];
    let q = build_candidate_queue(
        &candidates,
        "priority_weighted",
        None,
        &HashMap::new(),
        None,
    );
    assert_eq!(q[0].provider_account_id, "norm");
    assert_eq!(q[1].provider_account_id, "cool");
}

#[test]
fn exhausted_quota_candidate_is_excluded() {
    let candidates = vec![
        make_candidate("healthy", 1, 10),
        make_candidate("spent", 1, 100),
    ];
    let mut snaps: HashMap<String, HealthSnapshot> = HashMap::new();
    snaps.insert(
        "spent".to_string(),
        HealthSnapshot {
            status: "active".to_string(),
            active_concurrency: 0,
            failure_count: 0,
            breaker_open: false,
            balance_status: Some(BalanceStatus {
                provider_account_id: "spent".to_string(),
                display: "quota exhausted".to_string(),
                reason: Some("provider quota exhausted".to_string()),
                should_deprioritize: false,
                is_unavailable: true,
                remaining_ratio: Some(0.0),
            }),
        },
    );
    let q = build_candidate_queue(&candidates, "priority_weighted", None, &snaps, None);
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].provider_account_id, "healthy");
}
