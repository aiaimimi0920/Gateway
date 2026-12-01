//! Unit tests for OpenCode Console & Go validation, catalog filtering, session headers,
//! secret keep-bindings, dual-product billing isolation, and Go usage parsing.
use super::*;
use crate::console::secrets::{redact_route_document, resolve_secret_patches, SecretPatch};
use crate::protocol::{openai, responses as responses_proto};
use crate::routing::config::{RouteConfigStore, RouteConfigYaml};
use serde_json::json;
use std::collections::HashMap;

fn provider_doc(id: &str, preset: &str, base: &str, key: &str, enabled: bool) -> serde_json::Value {
    json!({
        "id": id,
        "preset": preset,
        "base_url": base,
        "explicit_credentials_only": true,
        "supported_models": ["kimi-k3"],
        "credentials": [{
            "id": format!("{id}-acc"),
            "api_key": key,
            "enabled": enabled,
            "supported_models": ["kimi-k3"]
        }]
    })
}

fn compile_one(provider: serde_json::Value) -> anyhow::Result<RouteConfigStore> {
    let doc: RouteConfigYaml = serde_json::from_value(json!({"providers": [provider]}))?;
    RouteConfigStore::from_document(doc)
}

#[test]
fn opencode_declaration_locks_product_origin_and_key_format() {
    for (preset, base, other_base) in [
        (METERED_PRESET, METERED_BASE, GO_BASE),
        (GO_PRESET, GO_BASE, METERED_BASE),
    ] {
        let ok = provider_doc(preset, preset, base, "oc_sk_synthetic_key_123", true);
        let store = compile_one(ok).unwrap();
        assert_eq!(
            store.snapshot().resolve_candidates(Some("kimi-k3")).len(),
            1
        );

        let wrong_host = provider_doc(preset, preset, other_base, "oc_sk_synthetic_key_123", true);
        assert!(compile_one(wrong_host).is_err());

        let public_key = provider_doc(preset, preset, base, "public", true);
        assert!(compile_one(public_key).is_err());

        let mut cred_override = provider_doc(preset, preset, base, "sk-legacy-zen-123", true);
        cred_override["credentials"][0]["base_url"] = json!(other_base);
        assert!(compile_one(cred_override).is_err());
    }
}

#[test]
fn opencode_secret_keep_blocks_cross_product_retargeting() {
    let active: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [provider_doc("pool", GO_PRESET, GO_BASE, "oc_sk_go_secret_1", true)]
    }))
    .unwrap();
    let mut draft = redact_route_document(&active).unwrap().document;
    assert!(!serde_json::to_string(&draft)
        .unwrap()
        .contains("oc_sk_go_secret_1"));
    let ops = [SecretPatch::keep(
        "/providers/0/credentials/0/api_key".to_string(),
    )];
    assert!(resolve_secret_patches(&active, draft.clone(), &ops).is_ok());
    draft.providers[0].preset = Some(METERED_PRESET.into());
    draft.providers[0].base_url = METERED_BASE.into();
    assert_eq!(
        resolve_secret_patches(&active, draft, &ops)
            .unwrap_err()
            .code(),
        "secret_keep_destination_changed"
    );
}

#[test]
fn opencode_shared_model_never_falls_back_from_go_to_metered() {
    for (go_enabled, rule_ids, expected) in [
        (true, vec![METERED_PRESET], vec![METERED_PRESET]),
        (true, vec![METERED_PRESET, GO_PRESET], vec![GO_PRESET]),
        (false, vec![METERED_PRESET, GO_PRESET], vec![]),
        (false, vec![], vec![]),
    ] {
        let rules = if rule_ids.is_empty() {
            vec![]
        } else {
            vec![json!({"pattern": "kimi-k3", "provider_ids": rule_ids})]
        };
        let doc: RouteConfigYaml = serde_json::from_value(json!({
            "providers": [
                provider_doc(METERED_PRESET, METERED_PRESET, METERED_BASE, "oc_sk_metered_1", true),
                provider_doc(GO_PRESET, GO_PRESET, GO_BASE, "oc_sk_go_plan_1", go_enabled)
            ],
            "model_routes": rules
        }))
        .unwrap();
        let store = RouteConfigStore::from_document(doc).unwrap();
        let snapshot = store.snapshot();
        let candidates = snapshot.resolve_candidates(Some("kimi-k3"));
        assert_eq!(
            candidates
                .iter()
                .map(|c| c.provider_account_id.as_str())
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn opencode_catalog_and_request_gate_enforce_free_tier_boundary() {
    let paid_chat = json!({
        "id": "gpt-6.1-sol",
        "type": "chat",
        "cost": {"text": {"input": {"price": 2.0}, "output": {"price": 8.0}}}
    });
    let free_chat = json!({
        "id": "deepseek-v4.1-flash-free",
        "type": "chat",
        "cost": {"text": {"input": {"price": 0.0}, "output": {"price": 0.0}}}
    });
    let big_pickle = json!({"id": "big-pickle", "type": "chat"});
    let embedding = json!({"id": "text-embedding-3-small", "type": "embedding"});
    let image_only = json!({"id": "gpt-image-2.5-sunburst", "type": "image"});

    assert!(catalog::catalog_accepts_item(Product::Metered, &paid_chat));
    assert!(catalog::catalog_accepts_item(Product::Metered, &embedding));
    assert!(!catalog::catalog_accepts_item(Product::Metered, &free_chat));
    assert!(!catalog::catalog_accepts_item(
        Product::Metered,
        &big_pickle
    ));
    assert!(!catalog::catalog_accepts_item(
        Product::Metered,
        &image_only
    ));

    // OpenCode Go explicitly includes Go's free fallback chat models, while still excluding images.
    assert!(catalog::catalog_accepts_item(Product::Go, &paid_chat));
    assert!(catalog::catalog_accepts_item(Product::Go, &free_chat));
    assert!(catalog::catalog_accepts_item(Product::Go, &embedding));
    assert!(!catalog::catalog_accepts_item(Product::Go, &image_only));

    assert_eq!(
        catalog::ensure_model_callable(Product::Metered, "deepseek-v4.1-flash-free")
            .unwrap_err()
            .code
            .as_deref(),
        Some("opencode_free_tier_client_restricted")
    );
    assert_eq!(
        catalog::ensure_model_callable(Product::Metered, "opencode/big-pickle")
            .unwrap_err()
            .code
            .as_deref(),
        Some("opencode_free_tier_client_restricted")
    );
    assert!(catalog::ensure_model_callable(Product::Go, "beam-free").is_ok());
}

#[test]
fn opencode_headers_and_stateless_guards_behave_honestly() {
    let preset = crate::preset::get_builtin_preset(GO_PRESET).unwrap();
    let overrides =
        serde_json::from_value(json!({"base_url": GO_BASE, "api_key": "oc_sk_go_valid"})).unwrap();
    let account = crate::preset::compile_provider_account(&preset, &overrides);

    // Stateful Responses parameters are rejected pre-send with 400.
    let stateful_req = responses_proto::normalize_responses(json!({
        "model": "kimi-k3",
        "input": "hi",
        "previous_response_id": "resp_123"
    }))
    .unwrap();
    assert_eq!(
        responses::plan(&account, &stateful_req, "kimi-k3", false)
            .unwrap_err()
            .http_status,
        Some(400)
    );

    // Conversation endpoints receive x-opencode-session; Embeddings omit it.
    let chat_req = openai::normalize_chat_completions(json!({
        "model": "kimi-k3",
        "messages": [{"role": "user", "content": "hello"}]
    }))
    .unwrap();
    let chat_plan = crate::upstream::client::UpstreamClient::build_request_plan(
        &account, &chat_req, "kimi-k3", false,
    )
    .unwrap();
    let mut hdrs = rquest::header::HeaderMap::new();
    let mut ctx_map = HashMap::new();
    ctx_map.insert(
        crate::http::request_headers::opencode_session::CONTEXT.into(),
        "ses_caller_fixed_42".into(),
    );
    assert!(
        headers::finalize(&account, &chat_plan, &mut hdrs, Some(&ctx_map))
            .unwrap()
            .plan
            .is_none()
    );
    assert_eq!(hdrs["x-opencode-session"], "ses_caller_fixed_42");
    assert_eq!(hdrs["user-agent"], cli_identity::default_user_agent());
    assert_eq!(hdrs["authorization"], "Bearer oc_sk_go_valid");

    let emb_plan = RequestPlan {
        method: rquest::Method::POST,
        url: format!("{GO_BASE}/embeddings"),
        query: vec![],
        body: Some(json!({"model": "text-embedding-3-small", "input": "hello"})),
        response_kind: EndpointKind::Embeddings,
    };
    let mut emb_hdrs = rquest::header::HeaderMap::new();
    headers::finalize(&account, &emb_plan, &mut emb_hdrs, Some(&ctx_map)).unwrap();
    assert!(!emb_hdrs.contains_key("x-opencode-session"));
}

#[test]
fn opencode_go_usage_parser_validates_meters_without_fabricating_defaults() {
    let parsed = usage::parse_usage(&json!({
        "usage": {
            "rolling": {"status": "ok", "percent": 30, "resetsAt": "2026-11-29T16:00:00.000Z"},
            "weekly": {"status": "rate-limited", "percent": 100, "resetsAt": "2026-11-30T00:00:00.000Z"},
            "monthly": {"status": "ok", "percent": 45, "resetsAt": "2026-12-01T00:00:00.000Z"}
        }
    }))
    .unwrap();
    assert_eq!(parsed.rolling.percent, 30);
    assert_eq!(parsed.weekly.status, "rate-limited");
    assert_eq!(parsed.monthly.percent, 45);

    for bad in [
        json!({}),
        json!({"error": {"message": "OpenCode Go subscription required."}}),
        json!({"usage": {"rolling": {"status": "ok", "percent": 120}}}),
        json!({"usage": {"rolling": {"status": "unknown", "percent": 10}}}),
    ] {
        assert_eq!(usage::parse_usage(&bad).unwrap_err().http_status, Some(503));
    }
}

#[test]
fn opencode_free_tier_frames_a_real_anonymous_request() {
    // 真实预设账号：空 key 的匿名免费层。这里只走本地 framing，不发网络请求。
    let preset = crate::preset::get_builtin_preset(FREE_PRESET).unwrap();
    let overrides = serde_json::from_value(
        json!({ "base_url": crate::protocol::opencode::Product::Free.base_url(), "api_key": "" }),
    )
    .unwrap();
    let account = crate::preset::compile_provider_account(&preset, &overrides);
    assert_eq!(product(&account), Some(Product::Free));

    let req = openai::normalize_chat_completions(json!({
        "model": "big-pickle",
        "messages": [{ "role": "user", "content": "hi" }],
        "tools": [{ "type": "function", "function": { "name": "lookup_weather", "parameters": { "type": "object" } } }]
    }))
    .unwrap();
    let rejected = crate::upstream::client::UpstreamClient::build_request_plan(
        &account,
        &req,
        "big-pickle",
        false,
    )
    .err()
    .expect("buffered Chat must fail before building a sendable plan");
    assert_eq!(
        rejected.code.as_deref(),
        Some("opencode_free_chat_stream_required")
    );
    let msg_req = crate::protocol::anthropic::normalize_messages(json!({
        "model": "big-pickle",
        "max_tokens": 64,
        "messages": [{ "role": "user", "content": "hi" }]
    }))
    .unwrap();
    assert_eq!(
        messages::plan(&account, &msg_req, "big-pickle", false)
            .unwrap_err()
            .code
            .as_deref(),
        Some("opencode_free_chat_stream_required")
    );
    let resp_req = responses_proto::normalize_responses(json!({
        "model": "big-pickle",
        "input": "hi"
    }))
    .unwrap();
    assert_eq!(
        responses::plan(&account, &resp_req, "big-pickle", false)
            .unwrap_err()
            .code
            .as_deref(),
        Some("opencode_free_chat_stream_required")
    );
    let mut streaming = req.raw_body.clone();
    streaming["stream"] = json!(true);
    let req = openai::normalize_chat_completions(streaming).unwrap();
    let plan = crate::upstream::client::UpstreamClient::build_request_plan(
        &account,
        &req,
        "big-pickle",
        true,
    )
    .unwrap();
    let mut hdrs = rquest::header::HeaderMap::new();
    let framed = headers::finalize(&account, &plan, &mut hdrs, None).unwrap();

    // 匿名身份：固定 Bearer public + 每请求 40-hex project。
    assert_eq!(hdrs["authorization"], "Bearer public");
    let project = hdrs["x-opencode-project"].to_str().unwrap();
    assert_eq!(project.len(), 40, "{project}");
    assert!(project.chars().all(|c| c.is_ascii_hexdigit()), "{project}");

    // 请求体改写为官方 CLI 形状，映射随本次传输带回供响应侧还原。
    let framed_body = framed.plan.as_ref().expect("free tier rewrites the body");
    let body = framed_body.body.as_ref().unwrap();
    assert_eq!(body["stream"], json!(true));
    assert_eq!(
        body["max_completion_tokens"],
        json!(free_tier::MAX_COMPLETION_TOKENS)
    );
    let alias = body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|t| {
            t["function"]["name"]
                .as_str()
                .filter(|n| n.starts_with("mcp_"))
        })
        .expect("caller tool is aliased");
    let renames = framed
        .renames
        .as_ref()
        .expect("rename table follows the request");
    assert_eq!(renames.wire, free_tier::Wire::Chat);
    assert_eq!(renames.table.resolve(alias), Some("lookup_weather"));
}
