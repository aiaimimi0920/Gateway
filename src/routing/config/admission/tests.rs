use super::*;

#[test]
fn codex_catalog_is_scoped_to_admitted_accounts_and_snapshot_revisions() {
    use serde_json::json;
    let credential = |id: &str, window: u32| {
        json!({
            "id":id,"api_key":"fixture","headers":{"Chatgpt-Account-Id":id},"supported_models":["future"],
            "codex_catalog":{"account_digest":hex::encode(Sha256::digest(id)),"models":{
                "future":{"details":{"context_window":window}}
            }}
        })
    };
    let mut document = json!({"providers":[{"id":"codex","preset":"chatgpt-codex-oauth-official-api",
        "base_url":"https://chatgpt.com/backend-api/codex", "supported_models":["future"],
        "credentials":[credential("one",1000),credential("two",2000)]}],
        "account_groups":[{"id":"first","name":"First","provider_credential_ids":["one"]}]});
    let store =
        RouteConfigStore::from_document(serde_json::from_value(document.clone()).unwrap()).unwrap();
    let original = store.snapshot();
    let group = original.account_group_constraint(Some("first")).unwrap();
    let windows = |s: &RouteConfigSnapshot| {
        s.codex_declarations("future", Some(&group), None, &|_, _, _| true)
            .0
            .iter()
            .map(|c| c.details.context_window.unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(windows(&original), [1000]);
    assert!(original
        .codex_declarations("future", None, Some(&["other".into()]), &|_, _, _| true)
        .0
        .is_empty());
    assert!(original
        .codex_declarations("future", Some(&group), None, &|_, c, _| c != "one")
        .0
        .is_empty());
    assert_eq!(
        original
            .codex_declarations("future", None, None, &|_, _, _| true)
            .0
            .len(),
        2
    );
    assert_eq!(
        original.compiled().providers[0]
            .credential_counter
            .load(Ordering::Relaxed),
        0
    );
    document["providers"][0]["credentials"][0] = credential("one", 3000);
    let updated = store
        .replace_document(serde_json::from_value(document.clone()).unwrap())
        .unwrap();
    assert_eq!(windows(&updated), [3000]);
    assert_eq!(windows(&original), [1000]);
    assert!(Arc::ptr_eq(
        &original.compiled().providers[0].credential_counter,
        &updated.compiled().providers[0].credential_counter,
    ));
    assert!(matches!(
        store.replace_document(serde_json::from_value(document.clone()).unwrap()),
        Err(RouteConfigReplaceError::RevisionUnchanged)
    ));
    assert!(Arc::ptr_eq(&updated, &store.snapshot()));
    let mut invalid = document.clone();
    invalid["providers"][0]["max_concurrent_requests"] = json!(0);
    assert!(store
        .replace_document(serde_json::from_value(invalid).unwrap())
        .is_err());
    assert_eq!(windows(&store.snapshot()), [3000]);
    document["providers"][0]["credentials"][0]["headers"]["Chatgpt-Account-Id"] =
        json!("different");
    store
        .replace_document(serde_json::from_value(document).unwrap())
        .unwrap();
    assert!(windows(&store.snapshot()).is_empty());
}

#[test]
fn codex_modes_static_relay_only_advertises_the_admitted_desktop_loop() {
    let model = "gpt-6.3-astra";
    let store = RouteConfigStore::from_document(serde_json::from_value(serde_json::json!({
        "providers":[{"id":"relay","adapter":"openai_compatible","base_url":"https://relay.invalid/v1",
            "request_client_profile":"codex_cli","responses_path":"/responses","supported_models":[model],
            "credentials":[{"id":"one","api_key":"fixture"}]}]
    })).unwrap()).unwrap();
    let snapshot = store.snapshot();
    let (server, desktop) = snapshot.codex_declarations(model, None, None, &|_, _, _| true);
    assert!(server.is_empty() && desktop);
    assert!(
        !snapshot
            .codex_declarations(model, None, None, &|_, _, _| false)
            .1
    );
    let candidate = store.resolve_candidates(Some(model)).remove(0);
    assert!(snapshot
        .codex_mode_declaration("relay", &candidate.payload, model)
        .is_none());
}

fn store() -> RouteConfigStore {
    let store = RouteConfigStore::new();
    store
        .replace_document(
            serde_json::from_value(serde_json::json!({
                "providers":[{"id":"site","preset":"openai","base_url":"https://example.invalid",
                    "supported_models":["alias"],"model_map_targets":{"alias":["bad","good"]},
                    "credentials":[{"id":"plus","api_key":"fixture","supported_models":["bad"]},
                        {"id":"pro","api_key":"fixture","supported_models":["good"]}]}],
                "account_groups":[{"id":"plus","name":"Plus","provider_credential_ids":["plus"]},
                    {"id":"pro","name":"Pro","provider_credential_ids":["pro"]}]
            }))
            .unwrap(),
        )
        .unwrap();
    store
}

#[test]
fn catalogue_checks_never_consume_round_robin_or_choose_a_rejected_mapping() {
    let store = store();
    let snapshot = store.snapshot();
    let allow = |_: &str, _: &str, model: &str| model != "bad";
    for _ in 0..32 {
        assert!(snapshot.has_admitted_candidate("alias", None, None, &allow));
        assert!(!snapshot.has_admitted_candidate("alias", None, Some(&["other".into()]), &allow));
    }
    assert_eq!(
        snapshot.compiled().providers[0]
            .credential_counter
            .load(Ordering::Relaxed),
        0
    );
    let plus = snapshot.account_group_constraint(Some("plus")).unwrap();
    assert!(!snapshot.has_admitted_candidate("alias", Some(&plus), None, &allow));
    assert!(snapshot
        .resolve_candidates_admitted(Some("alias"), &plus, &allow, false)
        .candidates
        .is_empty());
    let all = snapshot.account_group_constraint(None).unwrap();
    for _ in 0..32 {
        let resolved = snapshot.resolve_candidates_admitted(Some("alias"), &all, &allow, false);
        assert_eq!(resolved.candidates.len(), 1);
        assert_eq!(
            resolved.candidates[0].upstream_model.as_deref(),
            Some("good")
        );
        assert_eq!(
            resolved.candidates[0].payload.credential_id.as_deref(),
            Some("pro")
        );
    }
}

#[test]
fn dynamic_recovery_never_reenables_manually_disabled_credentials_or_rules() {
    let store = store();
    let mut document = store.snapshot().document().clone();
    for credential in &mut document.providers[0].credentials {
        credential.enabled = Some(false);
    }
    store.replace_document(document).unwrap();
    let snapshot = store.snapshot();
    let all = snapshot.account_group_constraint(None).unwrap();
    assert!(!snapshot.has_admitted_candidate("alias", None, None, &|_, _, _| true));
    assert!(snapshot
        .resolve_candidates_admitted(Some("alias"), &all, &|_, _, _| true, false)
        .candidates
        .is_empty());
}

#[test]
fn vercel_catalog_applies_the_actual_account_tier_and_mapped_target() {
    let store = RouteConfigStore::new();
    let zero = "recursive/flint-v1.0";
    let credit = "alibaba/qwen-3-14b";
    let retired = "reflection/beam-free";
    store.replace_document(serde_json::from_value(serde_json::json!({
        "providers": [
            {"id":"vercel", "preset":"vercel-ai-gateway", "base_url":"https://ai-gateway.vercel.sh/v1",
             "supported_models":[zero, credit, retired],
             "model_map":{"old-single":retired, "credit-single":credit},
             "model_map_targets":{"old-multi":[retired], "mixed-targets":[retired,zero]},
             "credentials":[
                 {"id":"free", "api_key":"fixture", "supported_models":[zero, credit, retired]},
                 {"id":"credit", "api_key":"other-fixture", "auth_mode":"vercel_monthly_credit_key",
                  "model_selection":{"manual":[credit,retired],"fetched":[]}}
             ]},
            {"id":"other","preset":"openai","base_url":"https://example.invalid","api_key":"fixture","supported_models":["shared"]}
        ],
        "aliases":{"old-alias":"old-single"},
        "model_routes":[
            {"pattern":"*","provider_ids":["vercel"]},
            {"pattern":"shared","priority":20,"provider_ids":["vercel","other"]}
        ],
        "account_groups":[{"id":"free-only","name":"Free","provider_credential_ids":["free"]}]
    })).unwrap()).unwrap();
    let snapshot = store.snapshot();
    let all = snapshot.account_group_constraint(None).unwrap();
    let free_only = snapshot
        .account_group_constraint(Some("free-only"))
        .unwrap();
    let allow = |_: &str, _: &str, _: &str| true;
    let listed: HashSet<_> = snapshot
        .list_models()
        .into_iter()
        .map(|row| row.id)
        .collect();
    for model in [retired, "old-single", "old-multi", "old-alias"] {
        assert!(!listed.contains(model), "{model}");
        assert!(
            !snapshot.has_admitted_candidate(model, None, None, &allow),
            "{model}"
        );
        assert!(
            snapshot.resolve_candidates(Some(model)).is_empty(),
            "{model}"
        );
    }
    // Only the public spelling and the explicit operator mapping are advertised.
    // Legacy callers still resolve the wire ID with exactly the same tier checks.
    assert!(!listed.contains(credit));
    assert!(listed.contains("qwen3-14b"));
    assert!(listed.contains("credit-single"));
    for model in [credit, "qwen3-14b", "credit-single"] {
        assert!(
            !snapshot.has_admitted_candidate(model, Some(&free_only), None, &allow),
            "{model}"
        );
        let resolved = snapshot.resolve_candidates_admitted(Some(model), &all, &allow, false);
        assert_eq!(resolved.candidates.len(), 1);
        assert_eq!(
            resolved.candidates[0].upstream_model.as_deref(),
            Some(credit)
        );
        assert_eq!(
            resolved.candidates[0].payload.credential_id.as_deref(),
            Some("credit")
        );
    }
    assert!(listed.contains("mixed-targets"));
    assert_eq!(
        snapshot.resolve_candidates(Some("mixed-targets"))[0]
            .upstream_model
            .as_deref(),
        Some(zero)
    );
    assert!(listed.contains("shared"));
    assert_eq!(
        snapshot.resolve_candidates(Some("shared"))[0].provider_account_id,
        "other"
    );
}
