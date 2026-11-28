//! Unit contracts for AMD Radeon Token Factory preset, rc- key validation,
//! catalog filtering, honest Messages 400 rejections, and pts usage parsing.
use super::*;
use crate::{
    provider_discovery::model_catalog::{CatalogProvider, ModelCatalog},
    routing::config::{RouteConfigStore, RouteConfigYaml},
    upstream::client::UpstreamClient,
};
use serde_json::{json, Value};

const KEY: &str = "rc-0123456789abcdef0123456789abcdef0123456789abcdef";

fn document() -> Value {
    json!({
        "providers": [{
            "id": "amd-radeon",
            "preset": PRESET,
            "base_url": BASE,
            "explicit_credentials_only": true,
            "credentials": [{
                "id": "dev-key",
                "api_key": KEY,
                "supported_models": ["DeepSeek-V4-Flash"]
            }]
        }]
    })
}

fn compile(doc: Value) -> anyhow::Result<RouteConfigStore> {
    RouteConfigStore::from_document(serde_json::from_value::<RouteConfigYaml>(doc)?)
}

fn payload() -> ProviderAccountPayload {
    compile(document())
        .unwrap()
        .snapshot()
        .select_credential_probe_target("dev-key")
        .unwrap()
        .payload
}

#[test]
fn amd_radeon_preset_key_and_origin_validation() {
    let p = payload();
    let line = crate::implementation_lines::line_for_payload(&p).unwrap();
    assert_eq!(line.canonical_protocol_profile(), PROFILE);
    assert_eq!(line.feature_name(), "line-amd-radeon-official-api");
    assert!(p.default_model.is_none());

    for bad_key in ["", "rcc_cli_token", "sk-self-hosted", "rc-", "rc-bad\nkey"] {
        let mut doc = document();
        doc["providers"][0]["credentials"][0]["api_key"] = json!(bad_key);
        assert!(compile(doc).is_err(), "key '{bad_key}' must be rejected");
    }

    for (field, value) in [
        (
            "base_url",
            json!("https://developer.amd.com.cn.evil.invalid/radeon/api/v1"),
        ),
        ("auth_mode", json!("bearer")),
        ("responses_path", json!("/responses")),
        ("messages_path", json!("/messages")),
        ("headers", json!({"cookie": "foreign"})),
        ("extra_body", json!({"model": "other"})),
    ] {
        let mut doc = document();
        doc["providers"][0][field] = value;
        assert!(compile(doc).is_err(), "provider {field} override must fail");
    }
}

#[test]
fn amd_radeon_catalog_filters_non_chat_and_rejects_foreign_origin() {
    assert!(chat_model("DeepSeek-V4-Flash"));
    assert!(chat_model("Qwen3.8-27B"));
    assert!(chat_model("GLM-5.3-Flash"));
    for special in [
        "MinerU2.5-Pro",
        "OmniVoice",
        "Clef",
        "d3",
        "d3-flash",
        "MINERU2.5-PRO",
    ] {
        assert!(
            !chat_model(special),
            "{special} must not be treated as chat"
        );
    }
    assert!(!catalog_accepts_item(&json!({
        "id": "AudioOnly-Model",
        "architecture": { "output_modalities": ["audio"] }
    })));
    assert!(catalog_accepts_item(&json!({
        "id": "DeepSeek-V4-Flash",
        "architecture": { "output_modalities": ["text"] }
    })));

    let good = ModelCatalog {
        source_url: SOURCE.into(),
        account_base_url: None,
        checked_at: "2026-11-28T00:00:00Z".into(),
        models: vec!["DeepSeek-V4-Flash".into(), "Qwen3.8-27B".into()],
        supported_endpoints: Default::default(),
    };
    good.validate(Some(PRESET), BASE).unwrap();
    assert!(good
        .validate(Some(PRESET), "https://evil.invalid/radeon/api/v1")
        .is_err());

    let bad = ModelCatalog {
        models: vec!["DeepSeek-V4-Flash".into(), "MinerU2.5-Pro".into()],
        ..good
    };
    assert!(bad.validate(Some(PRESET), BASE).is_err());
    assert!(CatalogProvider::AmdRadeon.accepts(Some(PRESET), BASE));
}

#[test]
fn amd_radeon_messages_rejects_dropped_or_unsupported_params_before_send() {
    let p = payload();
    let base_msg = || {
        json!({
            "model": "claude-alias",
            "max_tokens": 128,
            "messages": [{"role": "user", "content": "hello"}]
        })
    };

    for (mutate, expected_code) in [
        (
            Box::new(|v: &mut Value| {
                v["top_p"] = json!(0.9);
            }) as Box<dyn Fn(&mut Value)>,
            "amd_radeon_messages_unsupported_parameter",
        ),
        (
            Box::new(|v: &mut Value| {
                v["top_k"] = json!(40);
            }),
            "amd_radeon_messages_unsupported_parameter",
        ),
        (
            Box::new(|v: &mut Value| {
                v["stop_sequences"] = json!(["END"]);
            }),
            "amd_radeon_messages_unsupported_parameter",
        ),
        (
            Box::new(|v: &mut Value| {
                v["thinking"] = json!({"type": "enabled", "budget_tokens": 1024});
            }),
            "amd_radeon_messages_thinking_budget_unsupported",
        ),
        (
            Box::new(|v: &mut Value| {
                v["thinking"] = json!({"type": "enabled"});
            }),
            "amd_radeon_messages_thinking_budget_unsupported",
        ),
        (
            Box::new(|v: &mut Value| {
                v["temperature"] = json!(1.5);
            }),
            "amd_radeon_messages_unsupported_parameter",
        ),
        (
            Box::new(|v: &mut Value| {
                v["custom_unlisted_param"] = json!(true);
            }),
            "amd_radeon_messages_unsupported_parameter",
        ),
    ] {
        let mut raw = base_msg();
        mutate(&mut raw);
        let req = crate::protocol::anthropic::normalize_messages(raw).unwrap();
        let err = UpstreamClient::build_request_plan(&p, &req, "DeepSeek-V4-Flash", false)
            .expect_err("unsupported parameter must fail pre-send");
        assert_eq!(err.http_status, Some(400));
        assert_eq!(err.code.as_deref(), Some(expected_code));
        assert!(!err.retryable);
        assert!(!err.should_fallback());
    }

    let mut valid_raw = base_msg();
    valid_raw["output_config"] = json!({"effort": "medium"});
    let req = crate::protocol::anthropic::normalize_messages(valid_raw).unwrap();
    let plan = UpstreamClient::build_request_plan(&p, &req, "DeepSeek-V4-Flash", false).unwrap();
    assert_eq!(plan.url, format!("{BASE}/messages"));
    assert_eq!(plan.response_kind, EndpointKind::Messages);
    let mut headers = rquest::header::HeaderMap::new();
    finalize_headers(&p, &plan, &mut headers).unwrap();
    assert_eq!(headers["authorization"], format!("Bearer {KEY}"));
    assert_eq!(headers["x-api-key"], KEY);
    assert_eq!(headers["anthropic-version"], ANTHROPIC_VERSION);
}

#[test]
fn amd_radeon_usage_parses_pts_and_rejects_unknown_quota() {
    let parsed = usage::parse_usage(&json!({
        "rpm_limit": 30,
        "daily_cost_limit_usd": 10,
        "daily_cost_used_usd": 1.8412,
        "daily_cost_remaining_usd": 8.1588,
        "daily_reset_timezone": "Asia/Shanghai",
        "daily_reset_at": "2026-11-29T00:00:00+08:00",
        "today": { "requests": 14, "total_tokens": 2048 }
    }))
    .unwrap();
    assert_eq!(parsed.unit, "pts");
    assert_eq!(parsed.daily_limit_pts, 10.0);
    assert_eq!(parsed.daily_used_pts, 1.8412);
    assert_eq!(parsed.daily_remaining_pts, 8.1588);
    assert_eq!(parsed.rpm_limit, Some(30));

    for bad in [
        json!({}),
        json!({"daily_cost_limit_usd": 10, "daily_cost_used_usd": null, "daily_cost_remaining_usd": 10}),
        json!({"daily_cost_limit_usd": -1, "daily_cost_used_usd": 0, "daily_cost_remaining_usd": 0}),
        json!({"error": {"message": "unavailable"}}),
    ] {
        assert!(usage::parse_usage(&bad).is_err());
    }
}
