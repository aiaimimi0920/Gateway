use super::*;
use serde_json::json;

fn doc() -> RouteConfigYaml {
    serde_json::from_value(json!({
        "providers":[
            {"id":"official","base_url":"https://example.invalid","api_key":"fixture",
             "supported_models":["gpt-5.4", "gpt-5.4-mini"]},
            {"id":"relay","base_url":"https://relay.invalid","credentials":[
                {"id":"a","api_key":"fixture","supported_models":["openai/gpt-5.4"]},
                {"id":"b","api_key":"fixture","supported_models":["GPT_5.4"]},
                {"id":"empty","api_key":"fixture","model_selection":{"manual":[],"fetched":[]}}
            ]},
            {"id":"web","base_url":"https://web.invalid","api_key":"fixture",
             "supported_models":["openai-gpt-5.4"]}
        ],
        "model_routes":[
            {"pattern":"gpt-5.4","provider_ids":["relay","official"],"priority":42,"pool":{"disabled_provider_ids":["official"]}},
            {"pattern":"openai/gpt-5.4","provider_ids":["relay"],"priority":10}
        ],
        "account_groups":[
            {"id":"only","name":"Only","provider_credential_ids":["b","empty"]},
            {"id":"deny","name":"Deny","provider_credential_ids":["a","b"],"disabled_models":["openai/gpt-5.4"]}
        ]
    })).unwrap()
}

#[test]
fn exact_names_preserve_distinct_versions_modes_and_foreign_namespaces() {
    for (raw, public) in [
        ("openai/gpt-5.4", "gpt-5.4"),
        ("OPENAI-GPT_5_4", "gpt-5.4"),
        ("anthropic/claude-opus-4.6", "claude-opus-4-6"),
        ("models/gemini-3.1-pro-preview", "gemini-3.1-pro-preview"),
        ("google/gemini-3-pro", "gemini-3-pro"),
        ("qwen/Qwen3-32B", "qwen3-32b"),
        ("deepseek-ai/DeepSeek-R1", "deepseek-r1"),
        ("智谱/GLM-5.2", "glm-5.2"),
        ("智谱AI/GLM-5.2", "glm-5.2"),
        ("通义千问/Qwen3-32B", "qwen3-32b"),
        ("月之暗面/Kimi-K2", "kimi-k2"),
        ("glm-5-2", "glm-5.2"),
        ("zai-glm-5-2", "glm-5.2"),
        ("@cf/zai-org/glm-5.3", "glm-5.3"),
        (
            "@cf/deepseek-ai/deepseek-v4.1-flash-1017",
            "deepseek-v4.1-flash-1017",
        ),
        ("deepseek-v4-1-flash-1214", "deepseek-v4.1-flash-1214"),
        ("ds-v4.1-flash-1017", "deepseek-v4.1-flash-1017"),
        ("deepseek-v4-1-flash-261017", "deepseek-v4.1-flash-261017"),
        ("anthropic/claude-fable-5.1", "claude-fable-5-1"),
        ("@cf/openai/gpt-oss-120b", "gpt-oss-120b"),
        ("alibaba/qwen-3-14b", "qwen3-14b"),
        ("minimaxai-minimax-m3-1-flash", "minimax-m3.1-flash"),
        ("bytedance-seed/seed-2-1-turbo", "seed-2.1-turbo"),
        ("mistralai/mistral-medium-3-5", "mistral-medium-3.5"),
        ("perplexity/sonar-pro", "perplexity-sonar-pro"),
        ("amazon/nova-pro-v1", "nova-pro-1.0"),
    ] {
        assert_eq!(automatic(raw), public);
    }
    for id in [
        "org/gpt-5.4",
        "未知/GLM-5.2",
        "智谱/GLM-5.2:free",
        "智谱/GLM-5.2/extra",
        "智谱/GLM-5.2-专用",
        "智谱/DeepSeek-V4.1-Flash",
        "deepseek/deepseek-v4.1-flash:batch",
        "~deepseek/deepseek-flash-latest",
        "@cf/custom/glm-5.2",
        "openrouter/auto",
        "openai/gpt-5.4:free",
        "gpt-5.4-mini",
        "gpt-5.4-2026-03-05",
        "gpt-5.4-thinking",
        "gemini-web-chat",
        "auto",
        "custom_ID",
        "gpt-54",
        "gpt-5.40",
        "openai/gpt-5.4/nested",
    ] {
        assert_eq!(automatic(id), id);
    }
}

#[test]
fn full_date_is_not_shortened_without_an_exact_mapping_for_that_revision() {
    let wire = "deepseek-v4-1-flash-261017";
    let public = "deepseek-v4.1-flash-1017";
    assert!(mapped_revision(public, wire));
    assert!(!mapped_revision("deepseek-v4.1-flash-1214", wire));
    assert!(!mapped_revision("deepseek-v4.1-flash", wire));
    assert!(!mapped_revision("deepseek-v4.1-pro-1017", wire));
    let document = serde_json::from_value(json!({
        "providers":[{"id":"vendor","base_url":"https://example.invalid","api_key":"fixture",
            "supported_models":[wire],"model_map":{(public):wire}}],
        "model_routes":[{"pattern":wire,"provider_ids":["vendor"]}]
    }))
    .unwrap();
    let store = RouteConfigStore::from_document(document).unwrap();
    let models = store.list_models();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, public);
    assert_eq!(
        store.resolve_candidates(Some(public))[0]
            .upstream_model
            .as_deref(),
        Some(wire)
    );
}

#[test]
fn chinese_namespace_merges_while_deepseek_revisions_route_independently() {
    let document = serde_json::from_value(json!({
        "providers":[
            {"id":"api","base_url":"https://api.invalid","api_key":"fixture",
             "supported_models":["glm-5.2","deepseek-v4.1-flash","deepseek-v4.1-flash-1017"]},
            {"id":"relay","base_url":"https://relay.invalid","api_key":"fixture",
             "supported_models":["智谱/GLM-5.2","深度求索/DeepSeek-V4.1-Flash-1017","deepseek-v4.1-flash-1214"]}
        ],
        "model_routes":[
            {"pattern":"智谱/GLM-5.2","provider_ids":["relay"],"pool":{}},
            {"pattern":"deepseek-v4.1-flash-1017","provider_ids":["relay","api"],
             "pool":{"disabled_provider_ids":["api"]}}
        ]
    })).unwrap();
    let store = RouteConfigStore::from_document(document).unwrap();
    assert_eq!(
        store
            .list_models()
            .into_iter()
            .map(|m| m.id)
            .collect::<Vec<_>>(),
        [
            "deepseek-v4.1-flash",
            "deepseek-v4.1-flash-1017",
            "deepseek-v4.1-flash-1214",
            "glm-5.2"
        ]
    );
    let wire = |id: &str| {
        store
            .resolve_candidates(Some(id))
            .into_iter()
            .map(|c| c.upstream_model.unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(wire("glm-5.2"), ["智谱/GLM-5.2", "glm-5.2"]);
    assert_eq!(wire("deepseek-v4.1-flash"), ["deepseek-v4.1-flash"]);
    assert_eq!(
        wire("deepseek-v4.1-flash-1017"),
        ["深度求索/DeepSeek-V4.1-Flash-1017"]
    );
    assert_eq!(
        wire("deepseek-v4.1-flash-1214"),
        ["deepseek-v4.1-flash-1214"]
    );
}

#[test]
fn pooled_inventory_order_native_rr_refresh_and_legacy_access() {
    let store = RouteConfigStore::from_document(doc()).unwrap();
    let snapshot = store.snapshot();
    assert_eq!(
        snapshot
            .list_models()
            .into_iter()
            .map(|m| m.id)
            .collect::<Vec<_>>(),
        ["gpt-5.4", "gpt-5.4-mini"]
    );
    assert!(!snapshot.has_admitted_candidate(
        "gpt-5.4",
        None,
        Some(&["official".into()]),
        &|_, _, _| true
    ));
    assert_eq!(
        snapshot
            .permitted_pool_id("gpt-5.4", &["openai/gpt-5.4".into()])
            .as_deref(),
        Some("openai/gpt-5.4")
    );
    for (id, native) in [("a", "openai/gpt-5.4"), ("b", "GPT_5.4")] {
        let c = store.resolve_candidates(Some("gpt-5.4"));
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].provider_account_id, "relay");
        assert_eq!(c[0].payload.credential_id.as_deref(), Some(id));
        assert_eq!(c[0].upstream_model.as_deref(), Some(native));
        assert_eq!(c[1].upstream_model.as_deref(), Some("openai-gpt-5.4"));
    }
    let mut next = snapshot.document().clone();
    next.model_routes[0]
        .pool
        .as_mut()
        .unwrap()
        .disabled_provider_ids = vec!["web".into()];
    let yaml = serde_yaml::to_string(&next).unwrap();
    store
        .replace_document(serde_yaml::from_str(&yaml).unwrap())
        .unwrap();
    let c = store.resolve_candidates(Some("openai/gpt-5.4"));
    assert_eq!(
        c.iter()
            .map(|c| c.provider_account_id.as_str())
            .collect::<Vec<_>>(),
        ["relay", "official"]
    );
    assert_eq!(
        snapshot.resolve_candidates(Some("gpt-5.4"))[1].provider_account_id,
        "web"
    );
}

#[test]
fn automatic_channels_join_single_route_without_replacing_explicit_maps() {
    let mut d = doc();
    d.model_routes.truncate(1);
    d.model_routes[0].pool = None;
    d.model_routes[0].provider_ids = vec!["official".into()];
    d.providers[0]
        .model_map
        .insert("gpt-5.4".into(), "vendor-override".into());
    let store = RouteConfigStore::from_document(d).unwrap();
    let candidates = store.resolve_candidates(Some("gpt-5.4"));
    assert_eq!(candidates.len(), 3);
    assert_eq!(
        candidates[0].upstream_model.as_deref(),
        Some("vendor-override")
    );
    assert_eq!(
        candidates[1].upstream_model.as_deref(),
        Some("openai/gpt-5.4")
    );
}

#[test]
fn switches_and_model_denials_are_not_bypassed_by_groups_or_wildcards() {
    let mut d = doc();
    d.model_routes.push(
        serde_json::from_value(json!({"pattern":"*","provider_ids":["official"],"priority":100}))
            .unwrap(),
    );
    let store = RouteConfigStore::from_document(d).unwrap();
    let s = store.snapshot();
    let g = s.account_group_constraint(Some("only")).unwrap();
    let allow = |_: &str, _: &str, native: &str| native == "GPT_5.4";
    assert!(s.has_admitted_candidate("gpt-5.4", Some(&g), None, &allow));
    let r = s.resolve_candidates_admitted(Some("gpt-5.4"), &g, &allow, true);
    assert_eq!(r.candidates.len(), 1);
    assert_eq!(r.candidates[0].payload.credential_id.as_deref(), Some("b"));
    let deny = s.account_group_constraint(Some("deny")).unwrap();
    assert!(!s.has_admitted_candidate("gpt-5.4", Some(&deny), None, &|_, _, _| true));
    assert!(s
        .resolve_candidates_admitted(Some("gpt-5.4"), &deny, &|_, _, _| true, true)
        .candidates
        .is_empty());
    let mut updated = s.document().clone();
    updated.model_routes[0]
        .pool
        .as_mut()
        .unwrap()
        .disabled_provider_ids = vec!["web".into(), "relay".into(), "official".into()];
    store.replace_document(updated).unwrap();
    let s = store.snapshot();
    assert!(!s.has_admitted_candidate("gpt-5.4", Some(&g), None, &|_, _, _| true));
    assert!(s
        .resolve_candidates_admitted(Some("gpt-5.4"), &g, &|_, _, _| true, true)
        .candidates
        .is_empty());
}

#[test]
fn manual_merge_and_split_refresh_even_when_provider_fingerprints_do_not_change() {
    let mut d = doc();
    d.providers[2].supported_models = vec!["special".into()];
    let store = RouteConfigStore::from_document(d.clone()).unwrap();
    d.model_routes[0].pool.as_mut().unwrap().members = vec!["special".into()];
    store.replace_document(d.clone()).unwrap();
    assert_eq!(
        store.resolve_candidates(Some("gpt-5.4"))[1]
            .upstream_model
            .as_deref(),
        Some("special")
    );
    assert!(!store.list_models().iter().any(|m| m.id == "special"));
    d.model_routes[0].pool.as_mut().unwrap().members.clear();
    d.model_routes[1].pool = Some(schema::ModelPoolPolicy {
        members: vec!["openai/gpt-5.4".into()],
        ..Default::default()
    });
    store.replace_document(d.clone()).unwrap();
    assert!(store.list_models().iter().any(|m| m.id == "special"));
    assert!(store.list_models().iter().any(|m| m.id == "openai/gpt-5.4"));
    d.model_routes[0]
        .pool
        .as_mut()
        .unwrap()
        .members
        .push("openai/gpt-5.4".into());
    assert!(store.replace_document(d).is_err());
}

#[test]
fn ordinary_exact_routes_gain_fixed_order_only_when_managed() {
    let mut document: RouteConfigYaml = serde_json::from_value(json!({
        "providers": (["a", "b"].map(|id| json!({
            "id": id, "base_url": "https://example.invalid", "api_key": "fixture",
            "supported_models": ["actual"]
        }))),
        "aliases": {"alias": "actual"},
        "model_routes": [{"pattern": "actual", "provider_ids": ["b", "a"]}]
    }))
    .unwrap();
    let store = RouteConfigStore::from_document(document.clone()).unwrap();
    assert!(store.snapshot().pool_order("alias", 0).is_none());
    document.model_routes[0].pool = Some(schema::ModelPoolPolicy::default());
    store.replace_document(document).unwrap();
    let snapshot = store.snapshot();
    let ranks = snapshot.pool_order("alias", 0).unwrap();
    assert_eq!((ranks["b"], ranks["a"]), (0, 1));
}

#[test]
fn manual_members_override_wildcards_and_unpinned_pools_keep_advisory_routing() {
    let document: RouteConfigYaml = serde_json::from_value(json!({
        "providers":[
            {"id":"official","base_url":"https://example.invalid","api_key":"fixture","supported_models":["gpt-5.4"]},
            {"id":"relay","base_url":"https://relay.invalid","api_key":"fixture","supported_models":["openai/gpt-5.4","GPT_5.4"]}
        ],
        "model_routes":[]
    }))
    .unwrap();
    let unpinned = RouteConfigStore::from_document(document)
        .unwrap()
        .snapshot();
    assert!(unpinned.pool_order("gpt-5.4", 0).is_none());
    assert_eq!(
        unpinned.permitted_pool_ids(
            "gpt-5.4",
            &["openai/gpt-5.4".into(), "GPT_5.4".into(), "other".into()]
        ),
        vec!["openai/gpt-5.4".to_string(), "GPT_5.4".to_string()]
    );

    let wildcard_manual: RouteConfigYaml = serde_json::from_value(json!({
        "providers":[
            {"id":"official","base_url":"https://example.invalid","api_key":"fixture","supported_models":["gpt-5.4"]},
            {"id":"relay","base_url":"https://relay.invalid","api_key":"fixture","supported_models":["openai/gpt-5.4"]}
        ],
        "model_routes":[
            {"pattern":"openai/*","provider_ids":["relay"],"priority":5},
            {"pattern":"gpt-5.4","provider_ids":["official"],"priority":20,"pool":{"members":["openai/gpt-5.4"]}}
        ]
    }))
    .unwrap();
    let pinned = RouteConfigStore::from_document(wildcard_manual)
        .unwrap()
        .snapshot();
    assert!(pinned.pool_order("gpt-5.4", 0).is_some());
    assert_eq!(
        pinned
            .list_models()
            .into_iter()
            .map(|m| m.id)
            .collect::<Vec<_>>(),
        ["gpt-5.4"]
    );
    let canonical_res = pinned.resolve_candidates_with_constraint(Some("gpt-5.4"), None);
    assert_eq!(
        canonical_res
            .candidates
            .iter()
            .map(|c| c.provider_account_id.as_str())
            .collect::<Vec<_>>(),
        ["official", "relay"]
    );
    assert_eq!(
        canonical_res.explicit_provider_ids,
        Some(vec!["official".to_string()])
    );
    let raw_res = pinned.resolve_candidates_with_constraint(Some("openai/gpt-5.4"), None);
    assert_eq!(
        raw_res
            .candidates
            .iter()
            .map(|c| c.provider_account_id.as_str())
            .collect::<Vec<_>>(),
        ["relay"]
    );
    assert_eq!(raw_res.explicit_provider_ids, Some(Vec::<String>::new()));
}
