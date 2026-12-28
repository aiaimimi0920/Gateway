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
        assert!(model.get("service_tiers").is_none());
        assert!(model.get("additional_speed_tiers").is_none());
        assert!(model.get("minimal_client_version").is_none());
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
    support::ConsoleStateFixture::new(serde_json::from_value(codex_document()).unwrap(), false)
}

fn codex_document() -> Value {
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
    json!({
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
                    "gpt-6.1-sol":{"details":{"supports_reasoning_summaries":true,"default_reasoning_summary":"auto",
                        "context_window":100000,"effective_context_window_percent":90,"auto_compact_token_limit":80000,
                        "prefer_websockets":true},"fast":true,"ultrafast":true,"efforts":["high"],"default_effort":"low"}
                }}
            }]}], "aliases":{"coding":"future-exact"}
    })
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
    assert!(body.get("models").is_none());
    let codex_url = format!("{url}?client_version=0.179.0-alpha.5.1");
    assert_eq!(
        client.get(&codex_url).send().await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    let native: Value = client
        .get(&codex_url)
        .bearer_auth(fixture.state.config.gateway_api_key.as_deref().unwrap())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(native["data"], body["data"]);
    let models = native["models"].as_array().unwrap();
    assert_eq!(models.len(), body["data"].as_array().unwrap().len());
    for (row, public) in models.iter().zip(body["data"].as_array().unwrap()) {
        assert_eq!(row["slug"], public["id"]);
        assert_eq!(row["service_tiers"], public["service_tiers"]);
        assert_eq!(
            row["additional_speed_tiers"],
            public["additional_speed_tiers"]
        );
        if let Some(levels) = public.get("supported_reasoning_levels") {
            assert_eq!(row["supported_reasoning_levels"], *levels);
        }
    }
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
    let astra = get("gpt-6.3-astra");
    assert_eq!(astra["default_reasoning_level"], "low");
    assert_eq!(
        astra["supported_reasoning_levels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["effort"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "low",
            "medium",
            "high",
            "xhigh",
            "max",
            "ultra",
            "persistent"
        ]
    );
    assert_eq!(astra["minimal_client_version"], "0.177.0");
    assert_eq!(astra["additional_speed_tiers"], json!(["fast"]));
    assert_eq!(astra["service_tiers"][0]["id"], "priority");
    assert_eq!(astra["service_tiers"][0]["name"], "Fast");
    assert!(astra.get("default_service_tier").is_none());
    assert!(get("gpt-6.1-sol").get("default_reasoning_level").is_none());
    let sol = get("gpt-6.1-sol");
    assert_eq!(sol["additional_speed_tiers"], json!(["fast", "ultrafast"]));
    assert_eq!(sol["auto_compact_token_limit"], 80000);
    assert_eq!(sol["effective_context_window_percent"], 90);
    assert_eq!(sol["default_reasoning_summary"], "auto");
    assert_eq!(sol["prefer_websockets"], true);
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
        assert!(!native.to_string().contains(private));
    }
}

#[tokio::test]
async fn codex_modes_invalidate_on_refresh_and_never_override_explicit_denials() {
    let f = codex_fixture();
    let mut document = codex_document();
    let astra = |body: Value| {
        body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == "gpt-6.3-astra")
            .unwrap()
            .clone()
    };
    let read = || async { astra(support::parse_json(get_models(&f, true).await).await) };
    assert_eq!(read().await["service_tiers"][0]["id"], "priority");
    let row =
        &mut document["providers"][0]["credentials"][0]["codex_catalog"]["models"]["gpt-6.3-astra"];
    row["fast"] = json!(false);
    row["efforts"] = json!([]);
    row["minimal_client_version"] = json!("0.181.0");
    f.state
        .route_config
        .replace_document(serde_json::from_value(document.clone()).unwrap())
        .unwrap();
    let denied = read().await;
    assert_eq!(denied["service_tiers"], json!([]));
    assert_eq!(denied["additional_speed_tiers"], json!([]));
    assert_eq!(denied["supported_reasoning_levels"], json!([]));
    assert_eq!(denied["minimal_client_version"], "0.181.0");
    assert!(denied.get("default_reasoning_level").is_none());
    document["providers"][0]["credentials"][0]["headers"]["Chatgpt-Account-Id"] = json!("changed");
    f.state
        .route_config
        .replace_document(serde_json::from_value(document).unwrap())
        .unwrap();
    assert!(read().await.get("service_tiers").is_none());
}

#[tokio::test]
async fn codex_modes_reject_unauthorized_or_unverified_generation_before_send() {
    let f = fixture(json!([]));
    for authenticated in [false, true] {
        let mut request = Request::post("/v1/responses").header("content-type", "application/json");
        if authenticated {
            let key = f.state.config.gateway_api_key.as_deref().unwrap();
            request = request.header("authorization", format!("Bearer {key}"));
        }
        let body = json!({"model":"gpt-6.3-astra", "input":"fixture", "service_tier":"priority",
            "reasoning":{"experimental":{"persistent":{"deadline":"24h"}}}});
        let response = Box::pin(
            build_router(f.state.clone())
                .oneshot(request.body(Body::from(body.to_string())).unwrap()),
        )
        .await
        .unwrap();
        if authenticated {
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            let error = support::parse_json(response).await;
            assert_eq!(error["error"]["code"], "responses_native_mode_required");
        } else {
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
    }
}

#[tokio::test]
async fn codex_modes_public_openai_origin_is_not_the_codex_ultra_catalog() {
    for (base, official) in [
        ("https://api.openai.com/v1", true),
        ("https://fixture.invalid/v1", false),
    ] {
        let fixture = support::ConsoleStateFixture::new(
            serde_json::from_value(json!({"providers":[{
            "id":"api", "preset":"openai", "api_key":"fixture", "base_url":base,
            "supported_models":["gpt-6.3-astra"]}]}))
            .unwrap(),
            false,
        );
        let body = support::parse_json(get_models(&fixture, true).await).await;
        let astra = &body["data"][0];
        assert_eq!(astra["id"], "gpt-6.3-astra");
        assert_eq!(astra.get("service_tiers").is_some(), official);
        assert!(astra.get("default_reasoning_level").is_none());
        if official {
            let levels = astra["supported_reasoning_levels"].as_array().unwrap();
            assert_eq!(levels.len(), 6);
            assert_eq!(levels[5]["effort"], "persistent");
        } else {
            assert!(astra.get("supported_reasoning_levels").is_none());
        }
    }
}

#[tokio::test]
#[ignore = "requires GATEWAY_TEST_CODEX and an installed Codex app-server"]
async fn codex_modes_real_app_server_model_list() {
    run_codex_probe("tests/python/codex_model_list_probe.py").await;
}

#[tokio::test]
#[ignore = "requires GATEWAY_TEST_CODEX with Persistent turn budget support; mock Responses only"]
async fn codex_modes_real_app_server_persistent_turn_budget() {
    run_codex_probe("tests/python/codex_persistent_probe.py").await;
}

// Only the loopback catalog is exposed. Never mount the Gateway generation routes.
async fn run_codex_probe(script: &str) {
    let fixture = codex_fixture();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let router = build_router(fixture.state.clone());
    let read_only =
        axum::Router::new().route_service("/v1/models", axum::routing::get_service(router));
    let task = tokio::spawn(async move { axum::serve(listener, read_only).await.unwrap() });
    let result = tokio::process::Command::new("python")
        .args(["-B", script, &base])
        .env(
            "GATEWAY_FIXTURE_KEY",
            fixture.state.config.gateway_api_key.as_deref().unwrap(),
        )
        .kill_on_drop(true)
        .status()
        .await
        .unwrap();
    task.abort();
    assert!(result.success());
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
