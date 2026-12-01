use super::*;
use axum::{
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};

#[tokio::test]
async fn together_catalog_parses_top_level_array_and_filters_non_callable_modalities() {
    let kind = CatalogProvider::Together;
    let key = "together-directory-fixture-only";
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}{}",
        listener.local_addr().unwrap(),
        url::Url::parse(kind.source()).unwrap().path()
    );
    let app = Router::new().route(
        "/v1/models",
        get(move |headers: HeaderMap| async move {
            if headers["authorization"] != format!("Bearer {key}").as_str() {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({"error":key})),
                );
            }
            (
                StatusCode::OK,
                Json(serde_json::json!([
                    {"id":"meta-llama/Llama-3.3-70B-Instruct-Turbo","type":"chat"},
                    {"id":"meta-llama/Llama-3.3-70B-Instruct-Turbo","type":"chat"},
                    {"id":"BAAI/bge-large-en-v1.5","type":"embedding"},
                    {"id":"black-forest-labs/FLUX.1-schnell","type":"image"},
                    {"id":"Salesforce/Llama-Rank-V1","type":"rerank"},
                    {"id":"cartesia/sonic","type":"audio"},
                    {"id":"meta-llama/Llama-Guard-3-8B","type":"moderation"},
                    {"id":"missing-type"},
                    {"type":"image"}
                ])),
            )
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = rquest::Client::builder().no_proxy().build().unwrap();
    let catalog = fetch_from(&client, &url, key, kind).await.unwrap();
    assert_eq!(catalog.models, ["meta-llama/Llama-3.3-70B-Instruct-Turbo",]);
    assert_eq!(
        catalog.supported_endpoints["meta-llama/Llama-3.3-70B-Instruct-Turbo"],
        ["/chat/completions", "/completions", "/responses"]
    );
    assert!(!catalog
        .models
        .contains(&"BAAI/bge-large-en-v1.5".to_string()));
    catalog
        .validate(Some("together-openai"), "https://api.together.ai/v1/")
        .unwrap();
    catalog
        .validate(Some("together-openai"), "https://api.together.xyz/v1")
        .unwrap();
    assert!(catalog
        .validate(Some("together-openai"), "https://api.together.ai")
        .is_err());
    assert!(catalog
        .validate(
            Some("together-openai"),
            "https://api.together.ai.evil.invalid/v1"
        )
        .is_err());
    assert!(catalog
        .validate(Some("openai"), crate::protocol::together::BASE)
        .is_err());
    let embedding_catalog = ModelCatalog {
        source_url: kind.source().into(),
        account_base_url: None,
        checked_at: catalog.checked_at.clone(),
        models: vec!["BAAI/bge-large-en-v1.5".into()],
        supported_endpoints: [("BAAI/bge-large-en-v1.5".into(), vec!["/embeddings".into()])].into(),
    };
    assert!(embedding_catalog
        .validate(Some("together-openai"), crate::protocol::together::BASE)
        .is_err());
    assert!(!fetch_from(&client, &url, "invalid", kind)
        .await
        .unwrap_err()
        .to_string()
        .contains(key));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}

#[test]
fn together_catalog_requires_a_supported_string_type() {
    for item in [
        serde_json::json!({"id":"missing"}),
        serde_json::json!({"id":"null", "type": null}),
        serde_json::json!({"id":"image", "type":"image"}),
    ] {
        assert!(!crate::protocol::together::catalog_accepts_item(&item));
    }
    assert!(!crate::protocol::together::catalog_accepts_item(
        &serde_json::json!({"type":"Embedding"})
    ));
}

#[test]
fn together_legacy_catalog_source_restores_text_routes_without_dedicated_embeddings() {
    let catalog: ModelCatalog = serde_json::from_value(serde_json::json!({
        "sourceUrl": crate::protocol::together::ALT_SOURCE,
        "checkedAt": "2026-12-01T00:00:00Z",
        "models": ["legacy-chat", "legacy-embedding"],
        "supportedEndpoints": {
            "legacy-chat": ["/chat/completions", "/responses"],
            "legacy-embedding": ["/embeddings"]
        }
    }))
    .unwrap();
    let preset = crate::preset::get_builtin_preset("together-openai").unwrap();
    let overrides = serde_json::from_value(serde_json::json!({
        "base_url": crate::protocol::together::ALT_BASE, "api_key": "fixture"
    }))
    .unwrap();
    let payload = crate::preset::compile_provider_account(&preset, &overrides);
    catalog
        .validate(Some("together-openai"), &payload.base_url)
        .unwrap();
    let mut hosted = payload.clone();
    crate::protocol::together::hydrate(
        &mut hosted,
        Some(&serde_json::json!({
            "model_catalog": catalog
        })),
    )
    .unwrap();
    let mut cached = payload;
    crate::protocol::together::configure(&mut cached, &catalog);
    for restored in [hosted, cached] {
        crate::protocol::call_flow::prepare(&restored).unwrap();
        let families = crate::protocol::together::families(&restored, Some("legacy-chat")).unwrap();
        assert!(families.contains(&crate::protocol::registry::OPENAI_CHAT_FAMILY.to_string()));
        assert!(
            !families.contains(&crate::protocol::registry::OPENAI_EMBEDDINGS_FAMILY.to_string())
        );
        assert!(
            crate::protocol::together::families(&restored, Some("legacy-embedding"))
                .unwrap()
                .is_empty()
        );
    }
    let mut legacy_without_endpoints = catalog;
    legacy_without_endpoints.supported_endpoints.clear();
    legacy_without_endpoints
        .validate(Some("together-openai"), crate::protocol::together::BASE)
        .unwrap();
    legacy_without_endpoints.source_url = "https://api.together.xyz.evil.invalid/v1/models".into();
    assert!(legacy_without_endpoints
        .validate(Some("together-openai"), crate::protocol::together::BASE)
        .is_err());
    assert_eq!(
        CatalogProvider::Together.source(),
        crate::protocol::together::SOURCE
    );
}
