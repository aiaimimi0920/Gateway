//! End-to-end HTTP/SSE route diagnostic contracts for Server-mode PostgreSQL routing:
//! 401/403 compliant fallback, cooling, protocol mismatch, catalog sync gap, and balance exhaustion.

#[path = "server_storage_support.rs"]
mod harness;

use axum::http::StatusCode;
use harness::{
    build_server_state, connect_fixtures, provision_bundle_and_key, reset_database_and_redis,
    send_post_json, spawn_mock_upstream, MockBehavior,
};
use neuro_gateway::routing::config::RouteConfigYaml;
use serde_json::json;

#[tokio::test]
#[ignore = "requires isolated GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL and REDIS_URL fixtures"]
async fn http_sse_diagnostics_cover_401_403_fallback_cooling_and_protocol_mismatch() {
    let (pg, redis, db_url, redis_url) = connect_fixtures().await;
    reset_database_and_redis(&pg, &redis).await;
    let (base_url, mock, server) = spawn_mock_upstream().await;

    mock.set_behavior(
        "key-401",
        MockBehavior::Status(
            StatusCode::UNAUTHORIZED,
            json!({"error":{"code":"token_expired","message":"expired"}}),
        ),
    );
    mock.set_behavior(
        "key-403",
        MockBehavior::Status(
            StatusCode::FORBIDDEN,
            json!({"error":{"code":"insufficient_user_quota","message":"quota depleted"}}),
        ),
    );

    let dir = std::env::temp_dir().join(format!("gw-srv-diag-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("routes.yaml"),
        "providers: []\nmodel_routes: []\naliases: {}\n",
    )
    .unwrap();
    let state = build_server_state(
        &db_url,
        &redis_url,
        dir.join("routes.yaml"),
        dir.join("state"),
        "default",
    )
    .await;

    let doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [
            {
                "id": "prov-401",
                "label": "Prov 401",
                "adapter": "openai_compatible",
                "protocol_family": "openai_responses",
                "base_url": base_url,
                "responses_path": "/responses",
                "supported_models": ["model-fb"],
                "credentials": [{"id":"c-401","api_key":"key-401","supported_models":["model-fb"],"enabled":true}]
            },
            {
                "id": "prov-403",
                "label": "Prov 403",
                "adapter": "openai_compatible",
                "protocol_family": "openai_responses",
                "base_url": base_url,
                "responses_path": "/responses",
                "supported_models": ["model-fb"],
                "credentials": [{"id":"c-403","api_key":"key-403","supported_models":["model-fb"],"enabled":true}]
            },
            {
                "id": "prov-ok",
                "label": "Prov OK",
                "adapter": "openai_compatible",
                "protocol_family": "openai_responses",
                "base_url": base_url,
                "responses_path": "/responses",
                "supported_models": ["model-fb"],
                "credentials": [
                    {"id":"c-ok","api_key":"key-ok","supported_models":["model-fb"],"enabled":true},
                    {"id":"c-empty","api_key":"never-use","model_selection":{"manual":[],"fetched":[]},"enabled":true}
                ]
            },
            {
                "id": "prov-search-only",
                "label": "Search Only",
                "adapter": "search_api_compatible",
                "protocol_family": "search",
                "base_url": base_url,
                "supported_models": ["model-proto-mismatch"],
                "credentials": [{"id":"c-search","api_key":"key-search","supported_models":["model-proto-mismatch"],"enabled":true}]
            }
        ],
        "model_routes": [],
        "aliases": {}
    }))
    .unwrap();
    let rev0 = state.route_config.snapshot().revision().id().to_string();
    // Adding providers at the same origin must not adopt the existing account.
    let mut one = doc.clone();
    one.providers.truncate(1);
    one.aliases.insert("retired".into(), "model-fb".into());
    let initial = state
        .route_config_runtime
        .as_ref()
        .unwrap()
        .commit_document(&rev0, one, Some("seed shared origin".into()))
        .await
        .unwrap();
    state
        .route_config_runtime
        .as_ref()
        .unwrap()
        .commit_document(
            initial.revision().id(),
            doc,
            Some("seed diagnostic providers".into()),
        )
        .await
        .unwrap();

    let retired: bool =
        sqlx::query_scalar("SELECT enabled FROM gateway_model_aliases WHERE alias = 'retired'")
            .fetch_one(&pg)
            .await
            .unwrap();
    assert!(!retired);

    // Order prov-401 (300) -> prov-403 (200) -> prov-ok (100) so SSE request walks 401 -> 403 -> 200 OK.
    sqlx::query(
        r#"
        UPDATE gateway_platform_access_catalog pac
        SET routing_priority = CASE pc.provider_account_id
            WHEN 'prov-401' THEN 300
            WHEN 'prov-403' THEN 200
            ELSE 100
        END
        FROM gateway_provider_capability_catalog pc
        WHERE pac.provider_capability_id = pc.id
        "#,
    )
    .execute(&pg)
    .await
    .unwrap();

    let pa_ids: Vec<String> = sqlx::query_scalar("SELECT id FROM gateway_platform_access_catalog")
        .fetch_all(&pg)
        .await
        .unwrap();
    let (_b, key_id, token) =
        provision_bundle_and_key(&pg, &redis, "diag-bundle", "diag-key", &pa_ids).await;

    let context = neuro_gateway::db::access::resolve_access_key_route_context(
        &pg,
        &redis,
        &key_id,
        "model-fb",
        neuro_gateway::protocol::canonical::EndpointKind::Responses,
        1,
        None,
    )
    .await
    .unwrap();
    assert_eq!(context.route_candidates.len(), 3);
    for candidate in &context.route_candidates {
        let id = neuro_gateway::db::provider_credential_model_state_id(
            &candidate.provider_account_id,
            candidate.provider_credential_id.as_deref(),
            None,
            Some(&candidate.protocol_profile),
            "model-fb",
        );
        sqlx::query("INSERT INTO gateway_provider_credential_model_states (id, provider_account_id, provider_credential_id, provider_credential_ref, protocol_profile, model, status, failure_count, created_at, updated_at) VALUES ($1, $2, $3, $3, $4, 'model-fb', 'blocked', 1, now(), now())")
            .bind(id).bind(&candidate.provider_account_id).bind(&candidate.provider_credential_id).bind(&candidate.protocol_profile)
            .execute(&pg).await.unwrap();
    }
    let (blocked, body) = send_post_json(
        &state,
        "/v1/responses",
        &token,
        json!({"model":"model-fb","input":"blocked","stream":true}),
    )
    .await;
    assert_eq!(blocked, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(
        body.contains("authorized_candidates_cooling") && !body.contains("prov-ok"),
        "{body}"
    );
    assert!(mock.recorded_calls().is_empty());
    sqlx::query("UPDATE gateway_provider_credential_model_states SET status = 'cooling', cooldown_until = now() - interval '1 minute' WHERE model = 'model-fb'")
        .execute(&pg).await.unwrap();

    // 1. 401 -> 403 -> compliant fallback to prov-ok over real SSE!
    let (s_fb, b_fb) = send_post_json(
        &state,
        "/v1/responses",
        &token,
        json!({"model":"model-fb","input":"fallback test","stream":true}),
    )
    .await;
    assert_eq!(
        s_fb,
        StatusCode::OK,
        "expected compliant fallback after 401/403: {b_fb}"
    );
    assert!(mock
        .recorded_calls()
        .iter()
        .any(|c| c.authorization == "Bearer key-401"));
    assert!(mock
        .recorded_calls()
        .iter()
        .any(|c| c.authorization == "Bearer key-403"));
    assert!(mock
        .recorded_calls()
        .iter()
        .any(|c| c.authorization == "Bearer key-ok"));

    // 2. Cooling all providers -> precise authorized_candidates_cooling error!
    sqlx::query(
        "UPDATE gateway_provider_accounts SET status = 'cooling', cooldown_until = now() + interval '5 minutes' WHERE id IN ('prov-401', 'prov-403', 'prov-ok')",
    )
    .execute(&pg)
    .await
    .unwrap();
    let (s_cool, b_cool) = send_post_json(
        &state,
        "/v1/responses",
        &token,
        json!({"model":"model-fb","input":"cooling test","stream":true}),
    )
    .await;
    assert_eq!(s_cool, StatusCode::SERVICE_UNAVAILABLE, "{b_cool}");
    assert!(b_cool.contains("authorized_candidates_cooling"), "{b_cool}");

    // 3. Protocol mismatch: calling /v1/responses on search-only provider -> protocol_not_supported!
    let (s_proto, b_proto) = send_post_json(
        &state,
        "/v1/responses",
        &token,
        json!({"model":"model-proto-mismatch","input":"proto test","stream":false}),
    )
    .await;
    assert_eq!(s_proto, StatusCode::BAD_REQUEST, "{b_proto}");
    assert!(b_proto.contains("protocol_not_supported"), "{b_proto}");

    // 4. Capability disabled in PG catalog -> provider_catalog_not_synced!
    sqlx::query(
        "UPDATE gateway_provider_capability_catalog SET enabled = false WHERE model_code = 'model-fb'",
    )
    .execute(&pg)
    .await
    .unwrap();
    let _ = neuro_gateway::server_storage::reverse_sync::invalidate_access_projections(&pg, &redis)
        .await;
    let (s_unsync, b_unsync) = send_post_json(
        &state,
        "/v1/responses",
        &token,
        json!({"model":"model-fb","input":"unsynced test","stream":false}),
    )
    .await;
    assert_eq!(s_unsync, StatusCode::SERVICE_UNAVAILABLE, "{b_unsync}");
    assert!(
        b_unsync.contains("provider_catalog_not_synced"),
        "{b_unsync}"
    );

    // A direct rotation updates both stores, while linked deletion must use the route editor.
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;
    let path = "/v1/internal/gateway/provider-credentials/c-ok";
    let auth = format!("Bearer {}", harness::TEST_MGMT_TOKEN);
    let router = neuro_gateway::http::router::build_router(state.clone());
    let request = Request::put(path)
        .header("authorization", &auth)
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"payload":{"api_key":"test-rotation"}}).to_string(),
        ))
        .unwrap();
    assert_eq!(
        router.clone().oneshot(request).await.unwrap().status(),
        StatusCode::OK
    );
    let doc = sqlx::query_scalar::<_, sqlx::types::Json<RouteConfigYaml>>(
        "SELECT document_json FROM gateway_route_config_state WHERE namespace='default'",
    )
    .fetch_one(&pg)
    .await
    .unwrap()
    .0;
    let provider = doc.providers.iter().find(|p| p.id == "prov-ok").unwrap();
    assert_eq!(
        provider.credentials[0].api_key.as_deref(),
        Some("test-rotation")
    );
    let request = Request::delete(path)
        .header("authorization", &auth)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router.oneshot(request).await.unwrap().status(),
        StatusCode::CONFLICT
    );
    server.abort();
    let _ = std::fs::remove_dir_all(&dir);
}
