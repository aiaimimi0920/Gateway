//! Public model discovery publishes capability metadata only for admitted exact IDs.
use axum::{
    body::Body,
    http::{Request, StatusCode},
    response::Response,
};
use neuro_gateway::http::router::build_router;
use serde_json::{json, Value};
use tower::ServiceExt;

#[path = "../../console_contract_support/mod.rs"]
mod support;

async fn get_models(fixture: &support::ConsoleStateFixture, authenticated: bool) -> Response {
    let mut request = Request::get("/v1/models");
    if authenticated {
        let key = fixture.state.config.gateway_api_key.as_deref().unwrap();
        request = request.header("authorization", format!("Bearer {key}"));
    }
    Box::pin(build_router(fixture.state.clone()).oneshot(request.body(Body::empty()).unwrap()))
        .await
        .unwrap()
}

fn fixture(model_routes: Value) -> support::ConsoleStateFixture {
    support::ConsoleStateFixture::new(
        serde_json::from_value(json!({
            "providers": [{
                "id": "fixture", "base_url": "http://127.0.0.1:1", "api_key": "upstream-fixture",
                "supported_models": [
                    "gpt-6.3-astra", "gpt-6-astra", "gpt-6.2-astra", "gpt-6.2-sol", "gpt-6.1-sol", "gpt-5.5", "gpt-5.4", "gpt-5.4-mini",
                    "claude-sonnet-4-6", "claude-opus-4-7", "claude-opus-4-8",
                    "gemini-3.1-pro-preview", "gemini-3-flash-preview",
                    "text-embedding-3-small", "gpt-6.2-sol-unverified"
                ]
            }],
            "model_routes": model_routes,
            "aliases": {"coding": "gpt-6.2-sol"}
        }))
        .unwrap(),
        false,
    )
}

#[tokio::test]
async fn catalog_advertises_model_specific_openai_reasoning_levels() {
    let response = get_models(&fixture(json!([])), true).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = support::parse_json(response).await;
    assert_eq!(body["object"], "list");
    let rows = body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 16);
    let gpt6 = ["low", "medium", "high", "xhigh", "max"];
    let gpt5 = ["none", "low", "medium", "high", "xhigh"];
    for (id, default, expected) in [
        ("gpt-6.2-astra", "medium", gpt6),
        ("gpt-6.2-sol", "medium", gpt6),
        ("gpt-6.1-sol", "medium", gpt6),
        ("gpt-5.5", "medium", gpt5),
        ("gpt-5.4", "none", gpt5),
        ("gpt-5.4-mini", "none", gpt5),
    ] {
        let model = rows.iter().find(|row| row["id"] == id).unwrap();
        assert_eq!(model["object"], "model");
        assert!(model["created"].is_i64());
        assert_eq!(model["owned_by"], "neuro-gateway");
        assert_eq!(model["default_reasoning_level"], default, "{id}");
        if matches!(id, "gpt-6.2-sol" | "gpt-6.2-astra" | "gpt-6.1-sol") {
            assert_eq!(model["input_modalities"], json!(["text", "image"]), "{id}");
        }
        assert!(model.get("native_reasoning").is_none(), "{id}");
        let levels = model["supported_reasoning_levels"].as_array().unwrap();
        let efforts = levels
            .iter()
            .map(|level| {
                assert!(!level["description"].as_str().unwrap().is_empty());
                level["effort"].as_str().unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(efforts, expected, "{id}");
    }
    for id in ["gpt-6.3-astra", "gpt-6-astra"] {
        let model = rows.iter().find(|row| row["id"] == id).unwrap();
        assert_eq!(model["input_modalities"], json!(["text", "image"]));
        assert!(model.get("supported_reasoning_levels").is_none());
        assert!(model.get("default_reasoning_level").is_none());
    }
    for id in ["coding", "gpt-6.2-sol-unverified", "text-embedding-3-small"] {
        let model = rows.iter().find(|row| row["id"] == id).unwrap();
        assert!(model.get("default_reasoning_level").is_none(), "{id}");
        assert!(model.get("supported_reasoning_levels").is_none(), "{id}");
        assert!(model.get("native_reasoning").is_none(), "{id}");
        assert!(model.get("input_modalities").is_none(), "{id}");
    }
}

fn codex_fixture() -> support::ConsoleStateFixture {
    use sha2::{Digest, Sha256};
    let ids = [
        "gpt-6.3-astra",
        "gpt-6.1-sol",
        "gpt-6-astra",
        "gpt-6.2-sol",
        "gpt-6.2-astra",
        "future-exact",
        "text-only",
        "gpt-6.3-astra-custom",
        "unknown",
    ];
    support::ConsoleStateFixture::new(serde_json::from_value(json!({
        "providers":[{"id":"chatgpt", "preset":"chatgpt-codex-oauth-official-api",
            "protocol_profile":"chatgpt_codex_backend", "explicit_credentials_only":true,
            "call_flow":{"call_adapter":"auto","fingerprint_adapter":"codex_cli","special_adapter":"auto"},
            "base_url":"https://chatgpt.com/backend-api/codex", "supported_models":ids,
            "credentials":[{"id":"fixture-account", "api_key":"fixture-private-key",
                "headers":{"Chatgpt-Account-Id":"fixture-identity"}, "supported_models":ids,
                "codex_catalog":{"account_digest":hex::encode(Sha256::digest("fixture-identity")),"models":{
                    "future-exact":{"details":{"input_modalities":["text","image"],"context_window":32000,
                      "max_context_window":64000,"max_output_tokens":4096,"supports_parallel_tool_calls":false,
                      "support_verbosity":true,"supports_image_detail_original":true},
                      "efforts":["low","high"],"default_effort":"high"},
                    "not-routed":{"details":{"input_modalities":["text","image"]}},
                    "coding":{"details":{"context_window":123}},
                    "text-only":{"details":{"input_modalities":["text"],"supports_image_detail_original":true}},
                    "gpt-6.3-astra":{"details":{"context_window":64000}},
                    "gpt-6.1-sol":{"details":{},"efforts":["high"],"default_effort":"low"}
                }}
            }]}], "aliases":{"coding":"future-exact"}
    })).unwrap(),false)
}

#[tokio::test]
async fn codex_responses_plan_keeps_images_for_the_five_catalog_ids() {
    use neuro_gateway::{
        protocol::responses::normalize_responses, upstream::client::UpstreamClient,
    };
    let fixture = codex_fixture();
    let route = fixture.state.route_config.snapshot();
    let image = json!({"type":"input_image","image_url":"data:image/png;base64,iVBORw0KGgo="});
    for id in [
        "gpt-6.3-astra",
        "gpt-6.1-sol",
        "gpt-6-astra",
        "gpt-6.2-sol",
        "gpt-6.2-astra",
    ] {
        let candidate = route.resolve_candidates(Some(id)).pop().unwrap();
        let request = normalize_responses(json!({
            "model":id, "stream":true, "store":false, "instructions":"Describe the image.",
            "input":[{"role":"user","content":[{"type":"input_text","text":"Describe."}, image]}]
        }))
        .unwrap();
        // Build only: do not send the fixture credential or make a generation request.
        let plan =
            UpstreamClient::build_request_plan(&candidate.payload, &request, id, true).unwrap();
        assert_eq!(plan.url, "https://chatgpt.com/backend-api/codex/responses");
        let body = plan.body.unwrap();
        assert_eq!(body["model"], id);
        let part = &body["input"][0]["content"][1];
        assert_eq!(part["type"], "input_image", "{id}");
        assert_eq!(part["image_url"], image["image_url"], "{id}");
    }
}

#[tokio::test]
async fn isolated_http_catalog_projects_only_admitted_exact_capabilities() {
    let fixture = codex_fixture();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1/models", listener.local_addr().unwrap());
    let router = build_router(fixture.state.clone());
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap();
    assert_eq!(
        client.get(&url).send().await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    let response = client
        .get(&url)
        .bearer_auth(fixture.state.config.gateway_api_key.as_deref().unwrap())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    let body: Value = response.json().await.unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert_eq!(body["object"], "list");
    let rows = body["data"].as_array().unwrap();
    let get = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap();
    for id in [
        "gpt-6.3-astra",
        "gpt-6.1-sol",
        "gpt-6-astra",
        "gpt-6.2-sol",
        "gpt-6.2-astra",
    ] {
        assert_eq!(
            get(id)["input_modalities"],
            json!(["text", "image"]),
            "{id}"
        );
    }
    let future = get("future-exact");
    assert_eq!(future["input_modalities"], json!(["text", "image"]));
    assert_eq!(future["context_window"], 32000);
    assert_eq!(future["max_context_window"], 64000);
    assert_eq!(future["max_output_tokens"], 4096);
    assert_eq!(future["supports_parallel_tool_calls"], false);
    assert_eq!(future["supports_image_detail_original"], true);
    assert_eq!(future["support_verbosity"], true);
    assert_eq!(future["default_reasoning_level"], "high");
    assert_eq!(future["supported_reasoning_levels"][1]["effort"], "high");
    assert_eq!(get("gpt-6.3-astra")["context_window"], 64000);
    assert!(get("gpt-6.1-sol").get("default_reasoning_level").is_none());
    assert_eq!(get("text-only")["input_modalities"], json!(["text"]));
    assert!(get("text-only")
        .get("supports_image_detail_original")
        .is_none());
    for id in ["unknown", "coding", "gpt-6.3-astra-custom"] {
        assert_eq!(get(id).as_object().unwrap().len(), 4, "{id}");
    }
    for private in [
        "not-routed",
        "fixture-private-key",
        "fixture-identity",
        "fixture-account",
        "account_digest",
        "codex_catalog",
    ] {
        assert!(!body.to_string().contains(private));
    }
}

#[tokio::test]
async fn native_controls_are_not_advertised_as_openai_effort() {
    let response = get_models(&fixture(json!([])), true).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = support::parse_json(response).await;
    let rows = body["data"].as_array().unwrap();
    for (ids, protocol, parameter, levels) in [
        (
            &["claude-sonnet-4-6"][..],
            "anthropic_messages",
            "output_config.effort",
            &["low", "medium", "high", "max"][..],
        ),
        (
            &["claude-opus-4-7", "claude-opus-4-8"][..],
            "anthropic_messages",
            "output_config.effort",
            &["low", "medium", "high", "xhigh", "max"][..],
        ),
        (
            &["gemini-3.1-pro-preview"][..],
            "gemini_generate_content",
            "generationConfig.thinkingConfig.thinkingLevel",
            &["LOW", "MEDIUM", "HIGH"][..],
        ),
        (
            &["gemini-3-flash-preview"][..],
            "gemini_generate_content",
            "generationConfig.thinkingConfig.thinkingLevel",
            &["MINIMAL", "LOW", "MEDIUM", "HIGH"][..],
        ),
    ] {
        for id in ids {
            let model = rows.iter().find(|row| row["id"] == *id).unwrap();
            assert!(model.get("default_reasoning_level").is_none(), "{id}");
            assert!(model.get("supported_reasoning_levels").is_none(), "{id}");
            assert_eq!(
                model["native_reasoning"],
                json!({
                    "protocol": protocol, "parameter": parameter, "supported_levels": levels
                }),
                "{id}"
            );
        }
    }
}

#[tokio::test]
async fn catalog_metadata_does_not_bypass_auth_or_route_admission() {
    let fixture = fixture(json!([
        {"pattern": "gpt-6.2-astra", "provider_ids": ["fixture"], "enabled": false},
        {"pattern": "claude-sonnet-4-6", "provider_ids": ["fixture"], "enabled": false}
    ]));
    let unauthorized = get_models(&fixture, false).await;
    assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
    let response = get_models(&fixture, true).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = support::parse_json(response).await;
    let rows = body["data"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["id"] == "gpt-6.2-sol"));
    for id in ["gpt-6.2-astra", "claude-sonnet-4-6"] {
        assert!(rows.iter().all(|row| row["id"] != id), "{id}");
    }
}
