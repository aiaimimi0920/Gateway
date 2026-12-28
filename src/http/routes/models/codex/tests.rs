use super::*;
use crate::protocol::chatgpt::codex_client::BASE_URL;
use crate::routing::candidate::ProviderAccountPayload;
use crate::routing::config::RouteConfigStore;
use sha2::{Digest, Sha256};

fn insert(hosted: &mut HostedAstra, id: &str, base: &str, raw: Value) {
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter":"openai_compatible", "base_url":base, "api_key":"never-publish",
        "credential_id":id, "headers":{"Chatgpt-Account-Id":"private-subject"},
        "request_client_profile":"codex_cli", "responses_path":"/responses"
    }))
    .unwrap();
    hosted.record(ASTRA, "pg", id, &raw, &payload);
}

fn model(
    id: &str,
    hosted: &HostedAstra,
    groups: Option<&RouteAccountGroupConstraint>,
) -> PublicModel {
    PublicModel::hosted(
        ModelInfo {
            id: id.into(),
            object: "model".into(),
            created: 0,
            owned_by: "neuro-gateway".into(),
        },
        hosted,
        groups,
    )
}

#[test]
fn codex_modes_same_hosted_credential_keeps_model_specific_tiers() {
    let mut hosted = HostedAstra::default();
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter":"openai_compatible", "base_url":"https://api.openai.com/v1", "api_key":"fixture",
        "credential_id":"same", "responses_path":"/responses"
    }))
    .unwrap();
    for id in [ASTRA, "gpt-6.1-sol", "custom"] {
        hosted.record(id, "pg", "same", &json!({}), &payload);
    }
    assert_eq!(
        row(&model(ASTRA, &hosted, None))["additional_speed_tiers"],
        json!(["fast"])
    );
    assert_eq!(
        row(&model("gpt-6.1-sol", &hosted, None))["additional_speed_tiers"],
        json!(["fast", "ultrafast"])
    );
    assert!(row(&model("custom", &hosted, None))
        .get("service_tiers")
        .is_none());
}

#[test]
fn codex_modes_hosted_dual_projection_is_scoped_and_private() {
    let mut hosted = HostedAstra::default();
    insert(&mut hosted, "eligible", BASE_URL, json!({}));
    insert(
        &mut hosted,
        "restricted",
        BASE_URL,
        json!({"codex_catalog":{
            "account_digest":hex::encode(Sha256::digest("private-subject")),
            "models":{(ASTRA):{"details":{},"efforts":[],"fast":false}}
        }}),
    );
    let store = RouteConfigStore::from_document(
        serde_json::from_value(json!({
            "providers":[{"id":"pg","preset":"codex","base_url":BASE_URL,"supported_models":[ASTRA],
                "credentials":[{"id":"eligible","api_key":"fixture"}]}],
            "account_groups":[{"id":"one","name":"One","provider_credential_ids":["eligible"]}]
        }))
        .unwrap(),
    )
    .unwrap();
    let group = store
        .snapshot()
        .account_group_constraint(Some("one"))
        .unwrap();
    let allowed = model(ASTRA, &hosted, Some(&group));
    assert!(json!(&allowed).get("model_messages").is_none());
    let native = row(&allowed);
    let budget = &native["model_messages"]["persistent_turn_budget"];
    assert_eq!(budget["budget_seconds"], 86_400);
    assert!(budget["instructions"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));
    assert!(budget["deadline_template"]
        .as_str()
        .unwrap()
        .contains("{{ deadline }}"));
    assert!(budget.get("refresh_interval_seconds").is_none());
    for result in [json!(&allowed), row(&allowed)] {
        assert_eq!(
            result["supported_reasoning_levels"][6]["effort"],
            "persistent"
        );
        assert_eq!(result["additional_speed_tiers"], json!(["fast"]));
        assert_eq!(result["service_tiers"][0]["id"], "priority");
        assert_eq!(result["minimal_client_version"], "0.177.0");
        assert_eq!(result["default_reasoning_level"], "low");
        assert!(result.get("service_tier").is_none());
        for secret in ["never-publish", "private-subject", "eligible"] {
            assert!(!result.to_string().contains(secret));
        }
    }
    let mixed = model(ASTRA, &hosted, None);
    for result in [json!(&mixed), row(&mixed)] {
        assert!(result["model_messages"]
            .get("persistent_turn_budget")
            .is_none());
        assert_eq!(result["supported_reasoning_levels"], json!([]));
        assert_eq!(result["service_tiers"], json!([]));
        assert!(result.get("default_reasoning_level").is_none());
    }
    assert!(row(&model("alias", &hosted, None))
        .get("service_tiers")
        .is_none());
    assert!(row(&model("alias", &hosted, None))["model_messages"]
        .get("persistent_turn_budget")
        .is_none());
}

#[test]
fn codex_modes_unlisted_project_provider_cannot_claim_server_modes() {
    let mut hosted = HostedAstra::default();
    insert(&mut hosted, "one", BASE_URL, json!({}));
    assert_eq!(hosted.providers_requiring_catalog(), ["pg"]);
    hosted.require_listed_providers(&["other".to_string()].into());
    let response = row(&model(ASTRA, &hosted, None));
    assert_eq!(response["supports_desktop_persistent"], true);
    assert_eq!(response["service_tiers"], json!([]));
    assert_eq!(response["supported_reasoning_levels"], json!([]));
}

#[test]
fn codex_modes_hosted_desktop_relay_is_not_an_official_or_stale_directory() {
    for (base, raw, desktop) in [
        ("https://relay.invalid/v1", json!({}), true),
        (
            BASE_URL,
            json!({"codex_catalog":{"account_digest":"stale","models":{}}}),
            false,
        ),
    ] {
        let mut hosted = HostedAstra::default();
        insert(&mut hosted, "one", base, raw);
        let m = model(ASTRA, &hosted, None);
        for result in [json!(&m), row(&m)] {
            assert!(result["model_messages"]
                .get("persistent_turn_budget")
                .is_none());
            assert_eq!(result["supports_desktop_persistent"] == true, desktop);
            assert_ne!(result["additional_speed_tiers"], json!(["fast"]));
            assert!(!result.to_string().contains("\"effort\":\"persistent\""));
        }
    }
    let mut hosted = HostedAstra::default();
    insert(&mut hosted, "api", "https://api.openai.com/v1", json!({}));
    let public = row(&model(ASTRA, &hosted, None));
    assert_eq!(
        public["supported_reasoning_levels"][5]["effort"],
        "persistent"
    );
    assert_eq!(public["service_tiers"][0]["id"], "priority");
    assert!(public.get("minimal_client_version").is_none());
}
