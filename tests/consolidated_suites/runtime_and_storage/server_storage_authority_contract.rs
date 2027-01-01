//! End-to-end PostgreSQL + Redis + HTTP/SSE contracts for unified Server-mode storage commits,
//! freshness fencing, conflict protection, multi-instance convergence, and crash/Redis recovery.

#[path = "server_storage_support.rs"]
mod harness;

use axum::http::StatusCode;
use harness::{
    build_server_state, connect_fixtures, format_rfc3339, make_chatgpt_jwt,
    provision_bundle_and_key, reset_database_and_redis, send_get, send_post_json,
    spawn_mock_upstream, TEST_MGMT_TOKEN,
};
use neuro_gateway::db::{
    create_provider_account, create_provider_credential, replace_access_bundle_items,
    UpsertProviderAccountInput, UpsertProviderCredentialInput,
};
use neuro_gateway::routing::config::RouteConfigYaml;
use neuro_gateway::server_storage::{
    apply_reconciliation, preview_reconciliation, ReconcileConflictPolicy, ReconcileRequest,
};
use serde_json::json;
use time::OffsetDateTime;

#[tokio::test]
#[ignore = "requires isolated GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL and REDIS_URL fixtures"]
async fn reconcile_keeps_newer_pg_token_and_blocks_ambiguous_static_conflict() {
    let (pg, redis, _db_url, _redis_url) = connect_fixtures().await;
    reset_database_and_redis(&pg, &redis).await;
    let now_unix = OffsetDateTime::now_utc().unix_timestamp();

    let older_yaml_token =
        make_chatgpt_jwt("u@example.com", "acct-fresh", now_unix - 1200, "y-old");
    let newer_pg_token =
        make_chatgpt_jwt("u@example.com", "acct-fresh", now_unix + 500_000, "pg-new");
    let acct = create_provider_account(
        &pg,
        UpsertProviderAccountInput {
            label: "ChatGPT".into(),
            service_provider_key: Some("chatgpt".into()),
            service_provider_label: Some("ChatGPT".into()),
            adapter: "openai_compatible".into(),
            protocol_family: "openai_responses".into(),
            protocol_profile: None,
            status: Some("active".into()),
            source_kind: None,
            aggregator_api_mode: None,
            web_reverse_access_mode: None,
            source_notes: None,
            execution_mode: Some("direct_http".into()),
            endpoint_execution_modes: None,
            payload: json!({"adapter":"openai_compatible","baseUrl":"http://127.0.0.1:9/v1","apiKey":""}),
        },
    )
    .await
    .unwrap();
    let pg_cred = create_provider_credential(
        &pg,
        UpsertProviderCredentialInput {
            provider_account_id: acct.id.clone(),
            label: "u@example.com".into(),
            status: Some("active".into()),
            payload: json!({
                "apiKey": newer_pg_token,
                "refreshToken": "rt-pg-new",
                "headers": { "Chatgpt-Account-Id": "acct-fresh" }
            }),
            source_kind: None,
            source_path: None,
            source_hash: None,
            sync_mode: None,
            sync_state: None,
            sync_error: None,
        },
    )
    .await
    .unwrap();

    // Static provider with conflicting API key and NO expiry evidence.
    let static_acct = create_provider_account(
        &pg,
        UpsertProviderAccountInput {
            label: "Static API".into(),
            service_provider_key: Some("static_api".into()),
            service_provider_label: Some("Static API".into()),
            adapter: "openai_compatible".into(),
            protocol_family: "openai_chat".into(),
            protocol_profile: None,
            status: Some("active".into()),
            source_kind: None,
            aggregator_api_mode: None,
            web_reverse_access_mode: None,
            source_notes: None,
            execution_mode: Some("direct_http".into()),
            endpoint_execution_modes: None,
            payload: json!({"adapter":"openai_compatible","baseUrl":"http://127.0.0.1:9/static","apiKey":""}),
        },
    )
    .await
    .unwrap();
    let static_cred = create_provider_credential(
        &pg,
        UpsertProviderCredentialInput {
            provider_account_id: static_acct.id.clone(),
            label: "static-1".into(),
            status: Some("active".into()),
            payload: json!({"apiKey":"sk-pg-different","baseUrl":"http://127.0.0.1:9/static"}),
            source_kind: None,
            source_path: None,
            source_hash: None,
            sync_mode: None,
            sync_state: None,
            sync_error: None,
        },
    )
    .await
    .unwrap();

    let yaml_doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [
            {
                "id": acct.id,
                "adapter": "openai_compatible",
                "protocol_family": "openai_responses",
                "base_url": "http://127.0.0.1:9/v1",
                "supported_models": ["gpt-6.3-astra"],
                "credentials": [{
                    "id": "yaml-older-id",
                    "api_key": older_yaml_token,
                    "refresh_token": "rt-yaml-old",
                    "headers": { "Chatgpt-Account-Id": "acct-fresh" },
                    "enabled": true
                }]
            },
            {
                "id": static_acct.id,
                "adapter": "openai_compatible",
                "protocol_family": "openai_chat",
                "base_url": "http://127.0.0.1:9/static",
                "supported_models": ["gpt-4o"],
                "credentials": [{
                    "id": static_cred.id,
                    "api_key": "sk-yaml-different",
                    "enabled": true
                }]
            }
        ],
        "model_routes": [],
        "aliases": {}
    }))
    .unwrap();

    // Default FailOnAmbiguous rejects static conflict atomically without mutating DB.
    let err = apply_reconciliation(
        &pg,
        &redis,
        "default",
        &yaml_doc,
        &ReconcileRequest::default(),
    )
    .await
    .unwrap_err();
    assert_eq!(
        err.code.as_deref(),
        Some("reconciliation_conflicts_present")
    );

    // With PreferPgOnStaticConflict, apply succeeds AND preserves PG's strictly newer OAuth token!
    let req = ReconcileRequest {
        conflict_policy: ReconcileConflictPolicy::PreferPgOnStaticConflict,
        ..Default::default()
    };
    let applied = apply_reconciliation(&pg, &redis, "default", &yaml_doc, &req)
        .await
        .unwrap();
    assert_eq!(applied.counts.credentials_keep_pg, 2);
    let stored = neuro_gateway::db::get_provider_credential(&pg, &pg_cred.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.payload["api_key"], newer_pg_token);
    let preview = preview_reconciliation(&pg, "default", &yaml_doc, &req)
        .await
        .unwrap();
    assert!(preview.already_in_sync);
    let repeat = apply_reconciliation(&pg, &redis, "default", &yaml_doc, &req)
        .await
        .unwrap();
    assert!(repeat.already_in_sync && repeat.backup_id.is_none());
    assert_eq!(repeat.resulting_revision_id, applied.resulting_revision_id);
    let mut invalid = req.clone();
    invalid
        .provider_overrides
        .insert(yaml_doc.providers[0].id.clone(), "missing-id".into());
    assert!(
        !preview_reconciliation(&pg, "default", &yaml_doc, &invalid)
            .await
            .unwrap()
            .can_apply
    );
}

#[tokio::test]
#[ignore = "requires isolated GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL and REDIS_URL fixtures"]
async fn unified_commit_oauth_stale_refresh_authorization_restart_and_multi_instance() {
    let (pg, redis, db_url, redis_url) = connect_fixtures().await;
    reset_database_and_redis(&pg, &redis).await;
    let (base_url, mock, server) = spawn_mock_upstream().await;
    let now_unix = OffsetDateTime::now_utc().unix_timestamp();

    let dir_a = std::env::temp_dir().join(format!("gw-srv-a-{}", uuid::Uuid::new_v4()));
    let dir_b = std::env::temp_dir().join(format!("gw-srv-b-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();
    let empty_yaml = "providers: []\nmodel_routes: []\naliases: {}\n";
    std::fs::write(dir_a.join("routes.yaml"), empty_yaml).unwrap();
    std::fs::write(dir_b.join("routes.yaml"), empty_yaml).unwrap();

    let state_a = build_server_state(
        &db_url,
        &redis_url,
        dir_a.join("routes.yaml"),
        dir_a.join("state"),
        "default",
    )
    .await;
    let state_b = build_server_state(
        &db_url,
        &redis_url,
        dir_b.join("routes.yaml"),
        dir_b.join("state"),
        "default",
    )
    .await;

    // 1. Add a brand new provider + account via Console commit on Instance A.
    let token_v1 = make_chatgpt_jwt("dev@example.com", "acct-dev", now_unix + 3600, "v1");
    let exp_v1 = format_rfc3339(OffsetDateTime::from_unix_timestamp(now_unix + 3600).unwrap());
    let doc_v1: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [{
            "id": "custom-new-provider",
            "label": "New Provider",
            "adapter": "openai_compatible",
            "protocol_family": "openai_responses",
            "base_url": base_url,
            "responses_path": "/responses",
            "supported_models": ["model-new-x"],
            "credentials": [{
                "id": "cred-dev-1",
                "account_name": "dev@example.com",
                "api_key": token_v1,
                "refresh_token": "rt-v1",
                "expires_at": exp_v1,
                "headers": { "Chatgpt-Account-Id": "acct-dev" },
                "supported_models": ["model-new-x"],
                "enabled": true
            }]
        }],
        "model_routes": [{"pattern":"model-new-x","provider_ids":["custom-new-provider"]}],
        "aliases": {}
    }))
    .unwrap();

    let rt_a = state_a.route_config_runtime.as_ref().unwrap();
    let rev0 = state_a.route_config.snapshot().revision().id().to_string();
    let snap1 = rt_a
        .commit_document(&rev0, doc_v1.clone(), Some("add new provider".into()))
        .await
        .expect("commit v1 to PostgreSQL authority");

    // Create unauthorized key & authorized key (not yet granted).
    let (bundle_auth, _key_auth_id, token_auth) =
        provision_bundle_and_key(&pg, &redis, "auth-bundle", "auth-key", &[]).await;
    let (_bundle_unauth, _key_unauth_id, token_unauth) =
        provision_bundle_and_key(&pg, &redis, "unauth-bundle", "unauth-key", &[]).await;

    // Unauthorized key MUST be denied (403 access_key_not_authorized).
    let (s_unauth, b_unauth) = send_post_json(
        &state_a,
        "/v1/responses",
        &token_unauth,
        json!({"model":"model-new-x","input":"hi","stream":true}),
    )
    .await;
    assert_eq!(s_unauth, StatusCode::FORBIDDEN, "{b_unauth}");
    assert!(b_unauth.contains("access_key_not_authorized"), "{b_unauth}");

    // Explicitly grant ONLY to auth-bundle.
    let pa_ids: Vec<String> = sqlx::query_scalar(
        "SELECT pac.id FROM gateway_platform_access_catalog pac JOIN gateway_provider_capability_catalog pc ON pc.id = pac.provider_capability_id WHERE pc.provider_account_id = 'custom-new-provider'",
    )
    .fetch_all(&pg)
    .await
    .unwrap();
    assert!(
        !pa_ids.is_empty(),
        "capabilities & platform_access must be projected transactionally"
    );
    replace_access_bundle_items(&pg, &redis, &bundle_auth, &pa_ids)
        .await
        .unwrap();

    // Authorized key immediately sees model in /v1/models and succeeds via real SSE!
    let (m_status, m_json) = send_get(&state_a, "/v1/models", &token_auth).await;
    assert_eq!(m_status, StatusCode::OK);
    assert!(m_json["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["id"] == "model-new-x"));
    let (ok_s, ok_b) = send_post_json(
        &state_a,
        "/v1/responses",
        &token_auth,
        json!({"model":"model-new-x","input":"hi","stream":true}),
    )
    .await;
    assert_eq!(ok_s, StatusCode::OK, "{ok_b}");
    assert!(mock
        .recorded_calls()
        .iter()
        .any(|c| c.authorization == format!("Bearer {token_v1}")));

    // Unauthorized key STILL denied!
    let (still_denied, _) = send_post_json(
        &state_a,
        "/v1/responses",
        &token_unauth,
        json!({"model":"model-new-x","input":"hi","stream":true}),
    )
    .await;
    assert_eq!(still_denied, StatusCode::FORBIDDEN);

    // 2. OAuth re-authentication updates credential to token_v2 (+10 days).
    let token_v2 = make_chatgpt_jwt("dev@example.com", "acct-dev", now_unix + 864_000, "v2");
    let exp_v2 = format_rfc3339(OffsetDateTime::from_unix_timestamp(now_unix + 864_000).unwrap());
    let mut doc_v2 = doc_v1.clone();
    doc_v2.providers[0].credentials[0].api_key = Some(token_v2.clone());
    doc_v2.providers[0].credentials[0].refresh_token = Some("rt-v2".into());
    doc_v2.providers[0].credentials[0].expires_at = Some(exp_v2);
    let snap2 = rt_a
        .commit_document(
            snap1.revision().id(),
            doc_v2.clone(),
            Some("OAuth re-auth v2".into()),
        )
        .await
        .expect("commit v2");

    // Next real HTTP/SSE call MUST use token_v2, AND Console UI GET /route-config reflects rev2!
    let (v2_s, _) = send_post_json(
        &state_a,
        "/v1/responses",
        &token_auth,
        json!({"model":"model-new-x","input":"hi","stream":true}),
    )
    .await;
    assert_eq!(v2_s, StatusCode::OK);
    assert_eq!(
        mock.recorded_calls().last().unwrap().authorization,
        format!("Bearer {token_v2}")
    );
    let (ui_s, ui_json) = send_get(
        &state_a,
        "/v1/internal/gateway/console/route-config",
        TEST_MGMT_TOKEN,
    )
    .await;
    assert_eq!(ui_s, StatusCode::OK);
    assert_eq!(
        ui_json["routeConfig"]["revision"]["id"],
        snap2.revision().id()
    );

    // 3. Stale background OAuth refresh carrying older token_v1 MUST be rejected!
    let stale_err = rt_a
        .commit_automation_document(
            snap2.revision().id(),
            doc_v1.clone(),
            Some("stale refresh".into()),
        )
        .await
        .unwrap_err();
    assert_eq!(stale_err.code(), "console_redis_invalid_state");

    // 4. Multi-instance convergence: Instance B converges from PG (with stale empty YAML) and serves token_v2!
    let converged =
        neuro_gateway::server_storage::sync_worker::reconcile_if_behind(state_b.as_ref())
            .await
            .unwrap();
    assert!(converged);
    assert_eq!(
        state_b.route_config.snapshot().revision().id(),
        snap2.revision().id()
    );

    // 5. Concurrent commits against snap2: exactly one wins, one gets console_revision_conflict.
    let mut doc_c1 = doc_v2.clone();
    doc_c1.providers[0].label = Some("Concurrent 1".into());
    let mut doc_c2 = doc_v2.clone();
    doc_c2.providers[0].label = Some("Concurrent 2".into());
    let (r1, r2) = tokio::join!(
        rt_a.commit_document(snap2.revision().id(), doc_c1.clone(), Some("c1".into())),
        state_b
            .route_config_runtime
            .as_ref()
            .unwrap()
            .commit_document(snap2.revision().id(), doc_c2.clone(), Some("c2".into()),)
    );
    assert_ne!(
        r1.is_ok(),
        r2.is_ok(),
        "exactly one concurrent commit must win"
    );
    let winner_doc = if r1.is_ok() { doc_c1 } else { doc_c2 };
    let winner_rev = r1
        .as_ref()
        .or(r2.as_ref())
        .unwrap()
        .revision()
        .id()
        .to_string();
    let loser_err = r1.err().or(r2.err()).unwrap();
    assert_eq!(loser_err.code(), "console_revision_conflict");

    // 6. Disable credential -> immediate authorized_candidates_disabled.
    let _ = neuro_gateway::server_storage::sync_worker::reconcile_if_behind(state_a.as_ref()).await;
    let mut doc_disabled = winner_doc.clone();
    doc_disabled.providers[0].credentials[0].enabled = Some(false);
    let snap_dis = rt_a
        .commit_document(
            &winner_rev,
            doc_disabled.clone(),
            Some("disable cred".into()),
        )
        .await
        .unwrap();
    let (dis_s, dis_b) = send_post_json(
        &state_a,
        "/v1/responses",
        &token_auth,
        json!({"model":"model-new-x","input":"hi","stream":true}),
    )
    .await;
    assert_eq!(dis_s, StatusCode::SERVICE_UNAVAILABLE, "{dis_b}");
    assert!(dis_b.contains("authorized_candidates_disabled"), "{dis_b}");

    // 7. Re-enable, FLUSHDB Redis, AND restart server with empty YAML -> recovers completely from PostgreSQL!
    let mut doc_reenabled = doc_disabled;
    doc_reenabled.providers[0].credentials[0].enabled = Some(true);
    let snap_re = rt_a
        .commit_document(
            snap_dis.revision().id(),
            doc_reenabled,
            Some("re-enable".into()),
        )
        .await
        .unwrap();
    {
        let mut conn = redis.get().await.unwrap();
        let _: () = redis::cmd("FLUSHDB").query_async(&mut conn).await.unwrap();
    }
    let dir_c = std::env::temp_dir().join(format!("gw-srv-c-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir_c).unwrap();
    std::fs::write(dir_c.join("routes.yaml"), empty_yaml).unwrap();
    let state_c = build_server_state(
        &db_url,
        &redis_url,
        dir_c.join("routes.yaml"),
        dir_c.join("state"),
        "default",
    )
    .await;
    assert_eq!(
        state_c.route_config.snapshot().revision().id(),
        snap_re.revision().id()
    );
    let (rec_s, rec_b) = send_post_json(
        &state_c,
        "/v1/responses",
        &token_auth,
        json!({"model":"model-new-x","input":"hi","stream":true}),
    )
    .await;
    assert_eq!(
        rec_s,
        StatusCode::OK,
        "after Redis flush + restart from empty YAML: {rec_b}"
    );

    server.abort();
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    let _ = std::fs::remove_dir_all(&dir_c);
}
