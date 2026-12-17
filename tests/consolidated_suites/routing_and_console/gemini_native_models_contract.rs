//! Contract tests for Gemini native model discovery (`GET /v1beta/models` and
//! `GET /v1beta/models/*action`) and `/v1/models` protocol isolation.

use axum::{
    body::Body,
    http::{header::ALLOW, Method, Request, StatusCode},
    response::Response,
};
use neuro_gateway::{
    config::GatewayStorageMode, http::router::build_router, routing::config::RouteConfigYaml,
    state::AppState,
};
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

#[path = "../../console_contract_support/mod.rs"]
mod support;

const UPSTREAM_SECRET_GEMINI: &str = "test-upstream-gemini-credential-fixture";
const UPSTREAM_SECRET_OPENAI: &str = "test-upstream-openai-credential-fixture";

struct TempRoot(std::path::PathBuf);

impl TempRoot {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("gateway-{prefix}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct LocalDiscoveryFixture {
    _dir: TempRoot,
    state: Arc<AppState>,
}

impl LocalDiscoveryFixture {
    async fn new() -> Self {
        let dir = TempRoot::new("gemini-discovery");
        let document: RouteConfigYaml = serde_json::from_value(json!({
            "providers": [
                {
                    "id": "gemini-official",
                    "adapter": "gemini_api_compatible",
                    "protocol_family": "gemini",
                    "base_url": "https://generativelanguage.googleapis.com/v1beta",
                    "supported_models": [
                        "gemini-3.1-pro-preview",
                        "gemini-2.5-flash",
                        "gemini-2.5-flash-lite"
                    ],
                    "credentials": [
                        {
                            "id": "gem-cred-1",
                            "api_key": UPSTREAM_SECRET_GEMINI
                        }
                    ]
                },
                {
                    "id": "openai-bridge",
                    "adapter": "openai_compatible",
                    "protocol_family": "openai",
                    "base_url": "https://api.openai.com/v1",
                    "supported_models": [
                        "gemini-2.5-flash",
                        "gpt-5.4"
                    ],
                    "credentials": [
                        {
                            "id": "oa-cred-1",
                            "api_key": UPSTREAM_SECRET_OPENAI
                        }
                    ]
                },
                {
                    "id": "tavily-search",
                    "adapter": "search_api_compatible",
                    "protocol_family": "search",
                    "base_url": "https://api.tavily.com",
                    "search_path": "/search",
                    "supported_models": ["search"],
                    "credentials": [
                        {
                            "id": "search-cred-1",
                            "api_key": "tvly-secret"
                        }
                    ]
                },
                {
                    "id": "flow-media-only",
                    "adapter": "flow_web_compatible",
                    "protocol_family": "flow_media",
                    "base_url": "https://labs.google",
                    "supported_models": ["imagen-flow-only"],
                    "credentials": [
                        {
                            "id": "flow-cred-1",
                            "api_key": "flow-secret"
                        }
                    ]
                }
            ],
            "account_groups": [
                {
                    "id": "group-gemini",
                    "name": "Gemini Native Group",
                    "provider_credential_ids": ["gem-cred-1"]
                },
                {
                    "id": "group-openai",
                    "name": "OpenAI Bridge Group",
                    "provider_credential_ids": ["oa-cred-1"]
                }
            ],
            "model_routes": [],
            "aliases": {}
        }))
        .expect("route document");

        let mut config = support::test_config();
        config.storage_mode = GatewayStorageMode::Local;
        config.console.state_dir = dir.path().join("state");
        config.console.routes_file = dir.path().join("routes.yaml");
        std::fs::write(
            &config.console.routes_file,
            serde_yaml::to_string(&document).unwrap(),
        )
        .unwrap();

        let state = Box::pin(neuro_gateway::runtime::build_app_state(config))
            .await
            .expect("build local app state");
        Self { _dir: dir, state }
    }

    async fn create_access_key(&self, name: &str, metadata: Value) -> String {
        let resp = build_router(Arc::clone(&self.state))
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/v1/internal/gateway/access/keys")
                    .header("x-management-token", support::MANAGEMENT_TOKEN)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "ownerType": "user",
                            "ownerId": "fixture",
                            "resolvedProjectId": "local",
                            "resolvedTenantId": "local",
                            "keyKind": "normal",
                            "publicKeyPrefix": "sk-gw",
                            "displayName": name,
                            "metadata": metadata
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = support::parse_json(resp).await;
        body["token"]
            .as_str()
            .or_else(|| body["plainKey"].as_str())
            .expect("issued access key plaintext")
            .to_string()
    }

    async fn send(&self, req: Request<Body>) -> Response {
        Box::pin(build_router(Arc::clone(&self.state)).oneshot(req))
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn gemini_v1beta_models_enforces_auth_and_rejects_query_secrets_without_leaking() {
    let fx = Box::pin(LocalDiscoveryFixture::new()).await;
    let valid_key = fx.create_access_key("full-access", json!({})).await;

    // Missing credential -> 401
    let unauth = fx
        .send(Request::get("/v1beta/models").body(Body::empty()).unwrap())
        .await;
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    let unauth_text = serde_json::to_string(&support::parse_json(unauth).await).unwrap();
    assert!(!unauth_text.contains(UPSTREAM_SECRET_GEMINI));
    assert!(!unauth_text.contains(UPSTREAM_SECRET_OPENAI));

    // Wrong x-goog-api-key -> 401
    let bad_key = fx
        .send(
            Request::get("/v1beta/models")
                .header("x-goog-api-key", "wrong-gateway-key")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(bad_key.status(), StatusCode::UNAUTHORIZED);

    // Query ?key= secret is rejected with 400 and never echoed back
    let leaked_query_value = "query-secret-should-not-echo-998877";
    let query_key_resp = fx
        .send(
            Request::get(format!("/v1beta/models?key={leaked_query_value}"))
                .header("x-goog-api-key", &valid_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(query_key_resp.status(), StatusCode::BAD_REQUEST);
    let err_text = serde_json::to_string(&support::parse_json(query_key_resp).await).unwrap();
    assert!(!err_text.contains(leaked_query_value));
}

#[tokio::test]
async fn gemini_v1beta_models_filters_by_credential_capabilities_and_paginates() {
    let fx = Box::pin(LocalDiscoveryFixture::new()).await;

    let full_key = fx.create_access_key("full-key", json!({})).await;
    let openai_only_key = fx
        .create_access_key(
            "openai-group-only",
            json!({
                "accountGroupIds": ["group-openai"],
                "models": ["gemini-2.5-flash"]
            }),
        )
        .await;

    // Full key sees Gemini-capable models with accurate supportedGenerationMethods,
    // while search-only and media-only models are excluded from Gemini discovery.
    let mut collected = Vec::new();
    let mut next_token: Option<String> = None;
    let mut pages = 0usize;
    loop {
        let uri = match &next_token {
            Some(tok) => format!("/v1beta/models?pageSize=2&pageToken={tok}"),
            None => "/v1beta/models?pageSize=2".to_string(),
        };
        let resp = fx
            .send(
                Request::get(&uri)
                    .header("x-goog-api-key", &full_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = support::parse_json(resp).await;
        let page_models = body["models"].as_array().expect("models array");
        assert!(page_models.len() <= 2);
        collected.extend(page_models.iter().cloned());
        pages += 1;
        next_token = body["nextPageToken"].as_str().map(str::to_string);
        if next_token.is_none() {
            break;
        }
        assert!(pages <= 5, "pagination must terminate");
    }

    assert_eq!(pages, 2);
    let names: Vec<&str> = collected
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "models/gemini-2.5-flash",
            "models/gemini-2.5-flash-lite",
            "models/gemini-3.1-pro-preview",
            "models/gpt-5.4",
        ]
    );

    let pro = collected
        .iter()
        .find(|m| m["baseModelId"] == "gemini-3.1-pro-preview")
        .unwrap();
    assert_eq!(pro["displayName"], "gemini-3.1-pro-preview");
    assert_eq!(pro["thinking"], json!(true));
    assert_eq!(
        pro["supportedGenerationMethods"],
        json!(["generateContent", "streamGenerateContent", "countTokens"])
    );

    let gpt = collected
        .iter()
        .find(|m| m["baseModelId"] == "gpt-5.4")
        .unwrap();
    assert_eq!(
        gpt["supportedGenerationMethods"],
        json!(["generateContent", "streamGenerateContent"])
    );
    assert!(gpt.get("thinking").is_none());

    // OpenAI-group-scoped key can use gemini-2.5-flash ONLY via openai-bridge, so
    // countTokens is NOT advertised for that credential, and other models are hidden.
    let scoped_resp = fx
        .send(
            Request::get("/v1beta/models")
                .header("x-goog-api-key", &openai_only_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(scoped_resp.status(), StatusCode::OK);
    let scoped_body = support::parse_json(scoped_resp).await;
    let scoped_models = scoped_body["models"].as_array().unwrap();
    assert_eq!(scoped_models.len(), 1);
    assert_eq!(scoped_models[0]["name"], "models/gemini-2.5-flash");
    assert_eq!(
        scoped_models[0]["supportedGenerationMethods"],
        json!(["generateContent", "streamGenerateContent"])
    );

    // Single-model GET /v1beta/models/{model} enforces visibility & 405 on :action suffixes
    let get_visible = fx
        .send(
            Request::get("/v1beta/models/gemini-2.5-flash")
                .header("x-goog-api-key", &openai_only_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(get_visible.status(), StatusCode::OK);
    assert_eq!(
        support::parse_json(get_visible).await["name"],
        "models/gemini-2.5-flash"
    );

    let get_invisible = fx
        .send(
            Request::get("/v1beta/models/gemini-3.1-pro-preview")
                .header("x-goog-api-key", &openai_only_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(get_invisible.status(), StatusCode::NOT_FOUND);

    let get_action = fx
        .send(
            Request::get("/v1beta/models/gemini-2.5-flash:countTokens")
                .header("x-goog-api-key", &full_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(get_action.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(get_action.headers().get(ALLOW).unwrap(), "POST");

    // Invalid pagination params return 400; GET /v1/models stays OpenAI object: "list"
    for bad_uri in [
        "/v1beta/models?pageSize=0",
        "/v1beta/models?pageSize=abc",
        "/v1beta/models?pageToken=not-valid-cursor",
    ] {
        let bad = fx
            .send(
                Request::get(bad_uri)
                    .header("x-goog-api-key", &full_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST, "{bad_uri}");
    }

    let openai_catalog = fx
        .send(
            Request::get("/v1/models")
                .header("authorization", format!("Bearer {full_key}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(openai_catalog.status(), StatusCode::OK);
    let openai_body = support::parse_json(openai_catalog).await;
    assert_eq!(openai_body["object"], "list");
    assert!(openai_body["data"].is_array());
}
