use super::*;
use crate::routing::config::RouteConfigStore;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const MODEL: &str = "gpt-6.3-astra";

fn store() -> RouteConfigStore {
    let provider = |id: &str, fast: bool, efforts: Value| {
        json!({
            "id":id,"preset":"chatgpt-codex-oauth-official-api","supported_models":[MODEL],
            "base_url":crate::protocol::chatgpt::codex_client::BASE_URL,
            "credentials":[{"id":id,"api_key":"fixture","headers":{"Chatgpt-Account-Id":id},
              "codex_catalog":{"account_digest":hex::encode(Sha256::digest(id)),"models":{
                (MODEL):{"details":{},"fast":fast,"efforts":efforts}
              }}}]
        })
    };
    RouteConfigStore::from_document(
        serde_json::from_value(json!({"providers":[
            {"id":"generic","adapter":"openai_compatible","base_url":"https://fixture.invalid",
                "api_key":"synthetic","supported_models":[MODEL]},
            provider("no", false, json!(["low"])),
            provider("yes", true, json!(["low","persistent"]))
        ]}))
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn codex_modes_public_ultrafast_requires_official_origin_and_exact_listing() {
    let model = "gpt-6.2-sol";
    for (base, listing, allowed) in [
        ("https://api.openai.com/v1", model, true),
        ("https://api.openai.com/v1", "*", false),
        ("https://fixture.invalid/v1", model, false),
    ] {
        let store = RouteConfigStore::from_document(serde_json::from_value(json!({"providers":[{
            "id":"api","preset":"openai","base_url":base,"api_key":"fixture","supported_models":[listing]
        }]})).unwrap()).unwrap();
        let Some(candidate) = store.resolve_candidates(Some(model)).into_iter().next() else {
            assert_eq!(listing, "*");
            assert!(store
                .snapshot()
                .codex_declarations(model, None, None, &|_, _, _| true)
                .0
                .is_empty());
            continue;
        };
        let req = responses::normalize_responses(
            json!({"model":model,"input":"test","stream":true,"service_tier":"ultrafast"}),
        )
        .unwrap();
        let mut ctx = PipelineContext::new(req, None);
        ctx.cash_route_snapshot = Some(store.snapshot());
        let result = validate_send(&ctx, &candidate, &candidate.payload, model, false);
        assert_eq!(result.is_ok(), allowed, "{base} {listing} {result:?}");
    }
}

#[test]
fn codex_modes_ultrafast_requires_exact_credential_model_and_transport() {
    let slug = "gpt-6.1-sol";
    let raw = json!({"id":"sol","api_key":"fixture","headers":{"Chatgpt-Account-Id":"sol"},
    "codex_catalog":{"account_digest":hex::encode(Sha256::digest("sol")),"models":{
        (slug):{"details":{},"fast":false,"ultrafast":true},
        (MODEL):{"details":{},"fast":true,"ultrafast":true}
    }}});
    let store = RouteConfigStore::from_document(serde_json::from_value(json!({"providers":[{
        "id":"official","preset":"chatgpt-codex-oauth-official-api","supported_models":[slug,MODEL],
        "base_url":crate::protocol::chatgpt::codex_client::BASE_URL,"credentials":[raw.clone()]
    }]})).unwrap()).unwrap();
    for (model, tier, allowed) in [
        (slug, "ultrafast", true),
        (slug, "priority", false),
        (MODEL, "ultrafast", false),
    ] {
        let mut candidate = store.resolve_candidates(Some(model)).remove(0);
        let req = responses::normalize_responses(
            json!({"model":model,"input":[{"role":"user","content":"test"}],
            "stream":true,"store":false,"service_tier":tier}),
        )
        .unwrap();
        let mut ctx = PipelineContext::new(req, None);
        ctx.cash_route_snapshot = Some(store.snapshot());
        assert_eq!(
            validate_send(&ctx, &candidate, &candidate.payload, model, false).is_ok(),
            allowed
        );
        ctx.hosted_astra.database_routes = true;
        assert!(validate_send(&ctx, &candidate, &candidate.payload, model, false).is_err());
        // PostgreSQL identifies the concrete credential on both the route and its payload.
        candidate.provider_credential_id = Some("sol".into());
        candidate.payload.credential_id = Some("sol".into());
        ctx.hosted_astra
            .record(model, "official", "sol", &raw, &candidate.payload);
        assert!(ctx
            .hosted_astra
            .lookup(model, &candidate, &candidate.payload)
            .unwrap()
            .0
            .is_some());
        assert_eq!(
            validate_send(&ctx, &candidate, &candidate.payload, model, false).is_ok(),
            allowed
        );
        let mut changed = candidate.payload.clone();
        changed
            .headers
            .insert("Chatgpt-Account-Id".into(), "wrong".into());
        assert!(validate_send(&ctx, &candidate, &changed, model, false).is_err());
        candidate.model_fallback_hop = 1;
        assert!(validate_send(&ctx, &candidate, &candidate.payload, model, false).is_err());
    }
}

#[test]
fn codex_modes_hosted_priority_and_persistent_require_the_same_verified_destination() {
    let store = store();
    let mut candidate = store
        .resolve_candidates(Some(MODEL))
        .into_iter()
        .find(|c| c.provider_account_id == "yes")
        .unwrap();
    candidate.provider_account_id = "pg-only".into();
    candidate.provider_credential_id = Some("pg-cred".into());
    candidate.payload.credential_id = Some("pg-cred".into());
    for (tier, reasoning) in [
        ("priority", json!({"effort":"disabled"})),
        ("priority", json!({"effort":"persistent"})),
        ("fast", json!({"effort":"disabled"})),
        ("fast", json!({"effort":"persistent"})),
    ] {
        let req = responses::normalize_responses(json!({"model":MODEL,"stream":true,"store":false,
            "input":[{"role":"user","content":"fixture"}],"service_tier":tier, "reasoning":reasoning,
            "client_metadata":{"x-codex-turn-metadata":{"reasoning_effort":"persistent"}}
        })).unwrap();
        let mut ctx = PipelineContext::new(req, None);
        ctx.cash_route_snapshot = Some(store.snapshot());
        let check = |ctx: &PipelineContext, payload: &ProviderAccountPayload| {
            validate_send(ctx, &candidate, payload, MODEL, false)
        };
        assert!(check(&ctx, &candidate.payload).is_err());
        ctx.hosted_astra
            .record(MODEL, "pg-only", "pg-cred", &json!({}), &candidate.payload);
        check(&ctx, &candidate.payload).unwrap();
        let mut changed = candidate.payload.clone();
        changed
            .headers
            .insert("Chatgpt-Account-Id".into(), "other".into());
        assert!(check(&ctx, &changed).is_err());
        changed = candidate.payload.clone();
        changed.base_url = "https://api.openai.com/v1".into();
        assert!(check(&ctx, &changed).is_err());
        ctx.hosted_astra = Default::default();
        ctx.hosted_astra.record(MODEL, "pg-only", "pg-cred", &json!({"codex_catalog":{
            "account_digest":hex::encode(Sha256::digest("yes")),"models":{(MODEL):{"details":{},"fast":false}}
        }}), &candidate.payload);
        assert!(check(&ctx, &candidate.payload).is_err());
    }
}

#[test]
fn codex_modes_filter_aligned_rows_and_recheck_effective_transport() {
    let store = store();
    let snapshot = store.snapshot();
    let candidates = store.resolve_candidates(Some(MODEL));
    assert_eq!(candidates.len(), 3);
    for mut body in [
        json!({"service_tier":"priority"}),
        json!({"service_tier":"fast"}),
        json!({"service_tier":"fast","reasoning":{"experimental":{"persistent":{"deadline":"24h"}}}}),
        json!({"reasoning":{"effort":"persistent"}}),
        json!({"reasoning":{"effort":"disabled"},"client_metadata":{"x-codex-turn-metadata":"{\"reasoning_effort\":\"persistent\"}"}}),
        json!({"reasoning":{"effort":"disabled"},"input":[{"role":"developer","type":"message","content":[],
            "internal_chat_message_metadata_passthrough":{"content_item_kinds":["persistent_mode.instructions"]}}]}),
        json!({"reasoning":{"experimental":{"persistent":{"deadline":"24h"}}},"tools":[{"type":"clock"}]}),
        json!({"input":[{"type":"configuration_update","reasoning":{"experimental":{"persistent":{"deadline":"24h"}}}}]}),
        json!({"input":[{"type":"reasoning_deadline","deadline":"2026-12-25T06:00:00Z","reason":"activated"}]}),
    ] {
        body["model"] = json!(MODEL);
        body["stream"] = json!(true);
        body["store"] = json!(false);
        if body.get("input").is_none() {
            body["input"] = json!([{"role":"user","content":"test"}]);
        }
        let req = responses::normalize_responses(body).unwrap();
        assert!(!crate::pipeline::request_budget::replay_safe(&req));
        let mut ctx = PipelineContext::new(req, None);
        ctx.cash_route_snapshot = Some(snapshot.clone());
        let rows = candidates
            .iter()
            .map(|c| c.provider_account_id.as_str())
            .collect();
        let (kept, rows) =
            retain_native_tools(&mut ctx, candidates.clone(), Some(rows), None).unwrap();
        assert_eq!(rows.unwrap(), ["yes"]);
        assert_eq!(kept.len(), 1);
        let candidate = &kept[0];
        validate_send(&ctx, candidate, &candidate.payload, MODEL, false).unwrap();
        let mut changed = candidate.payload.clone();
        changed.base_url = "https://fixture.invalid".into();
        assert!(validate_send(&ctx, candidate, &changed, MODEL, false).is_err());
        let denied = candidates
            .iter()
            .filter(|c| c.provider_account_id != "yes")
            .cloned()
            .collect();
        let err = retain_native_tools::<()>(&mut ctx, denied, None, None).unwrap_err();
        assert_eq!(err.code.as_deref(), Some("responses_native_mode_required"));
        assert_eq!(ctx.route_attempt_count(), 0);
        let budget = &ctx.request_budget;
        budget
            .configure_wait(&ctx.canonical_req, None, true, true)
            .unwrap();
        budget.begin_attempt().unwrap();
        let denied = crate::error::classify_upstream_error(401, "Unauthorized", None);
        budget.allow_rejected_candidate_fallback(&denied);
        budget.allow_model_fallback_hop(&ctx.canonical_req, 1, &denied);
        let capacity = crate::error::classify_upstream_error(
            429,
            r#"{"error":{"code":"turn_rate_limit_exceeded","message":"Codex is at capacity, please try again later"}}"#,
            None,
        );
        budget.allow_capacity_readmission(&capacity);
        assert!(!budget.allow_search_readmission());
        assert_eq!(budget.remaining_attempts(), 0);
    }
}

#[test]
fn codex_modes_desktop_loop_without_catalog_is_not_a_server_mode_grant() {
    let store = RouteConfigStore::from_document(serde_json::from_value(json!({"providers":[
        {"id":"relay","adapter":"openai_compatible","base_url":"https://fixture.invalid/v1",
         "request_client_profile":"codex_cli","responses_path":"/responses","api_key":"fixture","supported_models":[MODEL]},
        {"id":"legacy","preset":"codex","base_url":crate::protocol::chatgpt::codex_client::BASE_URL,
         "api_key":"fixture","supported_models":[MODEL]}
    ]})).unwrap()).unwrap();
    let snapshot = store.snapshot();
    let candidates = store.resolve_candidates(Some(MODEL));
    let relay = candidates
        .iter()
        .find(|c| c.provider_account_id == "relay")
        .unwrap();
    let legacy = candidates
        .iter()
        .find(|c| c.provider_account_id == "legacy")
        .unwrap();
    assert!(snapshot
        .codex_mode_declaration("relay", &relay.payload, MODEL)
        .is_none());
    assert!(snapshot
        .codex_mode_declaration("legacy", &legacy.payload, MODEL)
        .is_some());
    let check = |extra: Value, candidate: &RouteCandidate, payload: &ProviderAccountPayload| {
        let mut body = json!({"model":MODEL,"stream":false,"reasoning":{"effort":"disabled"},
            "client_metadata":{"x-codex-turn-metadata":{"reasoning_effort":"persistent"}},
            "input":[{"role":"user","content":"test"}],"opaque":{"test":true}});
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let req = responses::normalize_responses(body).unwrap();
        assert!(!crate::pipeline::request_budget::replay_safe(&req));
        let mut ctx = PipelineContext::new(req, None);
        ctx.cash_route_snapshot = Some(snapshot.clone());
        validate_send(&ctx, candidate, payload, MODEL, false)
    };
    check(json!({}), relay, &relay.payload).unwrap();
    for extra in [
        json!({"service_tier":"priority"}),
        json!({"service_tier":"fast"}),
        json!({"reasoning":{"effort":"persistent"}}),
        json!({"reasoning":{"experimental":{"persistent":{"deadline":"24h"}}}}),
        json!({"input":[{"type":"clock_call"}]}),
        json!({"input":[{"type":"configuration_update","reasoning":{"effort":"persistent"}}]}),
    ] {
        assert!(check(extra.clone(), relay, &relay.payload).is_err());
        check(extra, legacy, &legacy.payload).unwrap();
    }
    let mut changed = relay.payload.clone();
    changed.base_url = "https://changed.invalid".into();
    assert!(check(json!({}), relay, &changed).is_err());
    let mut fallback = relay.clone();
    fallback.model_fallback_hop = 1;
    assert!(check(json!({}), &fallback, &fallback.payload).is_err());
}

#[test]
fn codex_modes_reject_conflicting_public_effort_and_unverified_tiers() {
    let err = responses::normalize_responses(json!({"model":MODEL,"input":"test",
        "reasoning":{"effort":"high","experimental":{"persistent":{"deadline":"24h"}}}}))
    .unwrap_err();
    assert_eq!(err.code.as_deref(), Some("conflicting_reasoning_modes"));
    let store = store();
    let req = responses::normalize_responses(
        json!({"model":MODEL,"input":"test","service_tier":"ultrafast"}),
    )
    .unwrap();
    let mut ctx = PipelineContext::new(req, None);
    ctx.cash_route_snapshot = Some(store.snapshot());
    let err =
        retain_native_tools::<()>(&mut ctx, store.resolve_candidates(Some(MODEL)), None, None)
            .unwrap_err();
    assert_eq!(err.code.as_deref(), Some("responses_native_mode_required"));
    assert!(err.message.contains("ultrafast"));
}

#[test]
fn codex_modes_public_api_keeps_explicit_fast_spelling_and_no_default() {
    let routes = RouteConfigStore::from_document(
        serde_json::from_value(json!({"providers":[{
            "id":"api","preset":"openai","base_url":"https://api.openai.com/v1",
            "api_key":"fixture","supported_models":[MODEL]
        }]}))
        .unwrap(),
    )
    .unwrap();
    let candidate = routes.resolve_candidates(Some(MODEL)).remove(0);
    for extra in [
        json!({}),
        json!({"service_tier":"fast"}),
        json!({"service_tier":"priority"}),
        json!({"service_tier":"fast","reasoning":{"experimental":{"persistent":{"deadline":"24h"}}}}),
    ] {
        let mut body =
            json!({"model":MODEL,"input":[{"role":"user","content":"fixture"}],"stream":true});
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let req = responses::normalize_responses(body.clone()).unwrap();
        let mut ctx = PipelineContext::new(req, None);
        ctx.cash_route_snapshot = Some(routes.snapshot());
        validate_send(&ctx, &candidate, &candidate.payload, MODEL, false).unwrap();
        let plan =
            UpstreamClient::build_request_plan(&candidate.payload, &ctx.canonical_req, MODEL, true)
                .unwrap();
        assert_eq!(
            plan.body.unwrap().get("service_tier"),
            body.get("service_tier")
        );
    }
}

#[cfg(feature = "line-dots-cloud-session-api")]
#[test]
fn codex_modes_fast_keeps_dots_native_tier_separate() {
    let routes = RouteConfigStore::from_document(
        serde_json::from_value(json!({"providers":[{
            "id":"dots", "preset":"dots", "base_url":dots::BASE_URL,
            "explicit_credentials_only":true,"supported_models":["actual-model"],
            "credentials":[{"id":"exact","api_key":"synthetic","supported_models":["actual-model"]}]
        }]}))
        .unwrap(),
    )
    .unwrap();
    let model = "actual-model";
    let candidate = routes.resolve_candidates(Some(model)).remove(0);
    for (tier, persistent, allowed) in [
        ("fast", false, true),
        ("fast", true, false),
        ("ultrafast", false, true),
        ("ultrafast", true, false),
        ("priority", false, false),
    ] {
        let mut body = json!({"model":model,"service_tier":tier,"input":"fixture"});
        if persistent {
            body["reasoning"] = json!({"effort":"persistent"});
        }
        let mut ctx = PipelineContext::new(responses::normalize_responses(body).unwrap(), None);
        ctx.cash_route_snapshot = Some(routes.snapshot());
        let result = validate_send(&ctx, &candidate, &candidate.payload, model, false);
        assert_eq!(result.is_ok(), allowed, "{result:?}");
    }
}

#[test]
fn codex_modes_fixed_effort_uses_declared_routes_but_keeps_ordinary_retry_policy() {
    let store = store();
    let make = |effort: &str| {
        let req = responses::normalize_responses(
            json!({"model":MODEL,"input":"test","reasoning":{"effort":effort}}),
        )
        .unwrap();
        let mut ctx = PipelineContext::new(req, None);
        ctx.cash_route_snapshot = Some(store.snapshot());
        ctx
    };
    let ctx = make("low");
    let mut candidates = store.resolve_candidates(Some(MODEL));
    retain_astra_effort(&ctx, &mut candidates).unwrap();
    assert_eq!(candidates.len(), 2);
    assert!(ctx.request_budget.remaining_attempts() > 1);
    let err = retain_astra_effort(&make("ultra"), &mut candidates).unwrap_err();
    assert_eq!(err.code.as_deref(), Some("unsupported_reasoning_effort"));
}

#[test]
fn codex_modes_do_not_infer_fast_or_persistent_from_user_content() {
    for tier in ["default", "auto", "flex"] {
        let req=responses::normalize_responses(json!({"model":MODEL,"input":"/fast /persistent", "service_tier":tier,
            "reasoning":{"effort":"ultra"}, "client_metadata":{"x-codex-turn-metadata":"{\"note\":\"persistent\"}"}})).unwrap();
        assert!(responses::NativeModes::requested(&req).is_none());
        assert!(crate::pipeline::request_budget::replay_safe(&req));
    }
}
