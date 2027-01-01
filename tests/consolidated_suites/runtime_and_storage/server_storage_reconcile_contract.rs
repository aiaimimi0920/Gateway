//! End-to-end split-brain reconciliation and rollback contract for Server-mode storage authority.

#[path = "server_storage_support.rs"]
mod harness;

use axum::http::StatusCode;
use harness::{
    build_server_state, connect_fixtures, format_rfc3339, make_chatgpt_jwt,
    provision_bundle_and_key, reset_database_and_redis, send_post_json, spawn_mock_upstream,
    MockBehavior,
};
use neuro_gateway::db::{
    create_provider_account, create_provider_credential, save_platform_access,
    save_provider_capability, UpsertPlatformAccessInput, UpsertProviderAccountInput,
    UpsertProviderCapabilityInput, UpsertProviderCredentialInput,
};
use neuro_gateway::routing::config::RouteConfigYaml;
use neuro_gateway::server_storage::{
    apply_reconciliation, preview_reconciliation, rollback_reconciliation, ReconcileRequest,
};
use serde_json::{json, Value};
use time::OffsetDateTime;

#[tokio::test]
#[ignore = "requires isolated GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL and REDIS_URL fixtures"]
async fn reconcile_resolves_vmjcv222_split_brain_and_serves_new_token_over_sse() {
    let (pg, redis, db_url, redis_url) = connect_fixtures().await;
    reset_database_and_redis(&pg, &redis).await;
    let (base_url, mock, server) = spawn_mock_upstream().await;
    let now_unix = OffsetDateTime::now_utc().unix_timestamp();

    let old_token = make_chatgpt_jwt(
        "vmjcv222@example.com",
        "acct-vmjcv222",
        now_unix - 3600,
        "old",
    );
    let new_token = make_chatgpt_jwt(
        "vmjcv222@example.com",
        "acct-vmjcv222",
        now_unix + 864_000,
        "new",
    );
    let old_exp = format_rfc3339(OffsetDateTime::from_unix_timestamp(now_unix - 3600).unwrap());
    let new_exp = format_rfc3339(OffsetDateTime::from_unix_timestamp(now_unix + 864_000).unwrap());

    mock.set_behavior(
        "yuecheng-key",
        MockBehavior::Status(
            StatusCode::FORBIDDEN,
            json!({"error":{"code":"insufficient_user_quota","message":"quota exceeded"}}),
        ),
    );
    mock.set_behavior(
        &old_token,
        MockBehavior::Status(
            StatusCode::UNAUTHORIZED,
            json!({"error":{"code":"token_expired","message":"expired"}}),
        ),
    );

    // Seed PostgreSQL with legacy diverged accounts (different IDs from YAML!) + PG-only account + historical audit.
    let pg_chatgpt = create_provider_account(
        &pg,
        UpsertProviderAccountInput {
            label: "ChatGPT Legacy PG".into(),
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
            payload: json!({"adapter":"openai_compatible","baseUrl":base_url,"apiKey":"","responsesPath":"/responses"}),
        },
    )
    .await
    .unwrap();
    let pg_cred = create_provider_credential(
        &pg,
        UpsertProviderCredentialInput {
            provider_account_id: pg_chatgpt.id.clone(),
            label: "vmjcv222".into(),
            status: Some("active".into()),
            payload: json!({
                "apiKey": old_token,
                "refreshToken": "rt-old-secret",
                "expiresAt": old_exp,
                "headers": { "Chatgpt-Account-Id": "acct-vmjcv222" },
                "supportedModels": ["gpt-6.3-astra"]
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
    sqlx::query("UPDATE gateway_provider_credentials SET last_error = 'HTTP 401 token_expired' WHERE id = $1")
        .bind(&pg_cred.id)
        .execute(&pg)
        .await
        .unwrap();

    let pg_yuecheng = create_provider_account(
        &pg,
        UpsertProviderAccountInput {
            label: "月城".into(),
            service_provider_key: Some("yuecheng".into()),
            service_provider_label: Some("月城".into()),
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
            payload: json!({"adapter":"openai_compatible","baseUrl":format!("{base_url}/yc"),"apiKey":"yuecheng-key","responsesPath":"/responses"}),
        },
    )
    .await
    .unwrap();
    // PG-only account that does not exist in YAML must be preserved untouched.
    let pg_only = create_provider_account(
        &pg,
        UpsertProviderAccountInput {
            label: "PG Only Provider".into(),
            service_provider_key: Some("pg_only".into()),
            service_provider_label: Some("PG Only".into()),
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
            payload: json!({"adapter":"openai_compatible","baseUrl":"http://127.0.0.1:9/pg-only","apiKey":"pg-only-key"}),
        },
    )
    .await
    .unwrap();

    let cap_gpt = save_provider_capability(
        &pg,
        &redis,
        None,
        UpsertProviderCapabilityInput {
            provider_account_id: pg_chatgpt.id.clone(),
            model_code: "gpt-6.3-astra".into(),
            endpoint_kind: "responses".into(),
            upstream_model: Some("gpt-6.3-astra".into()),
            enabled: true,
        },
    )
    .await
    .unwrap();
    let pa_gpt = save_platform_access(
        &pg,
        &redis,
        None,
        UpsertPlatformAccessInput {
            provider_capability_id: cap_gpt.id,
            model_code: "gpt-6.3-astra".into(),
            endpoint_kind: "responses".into(),
            upstream_model: Some("gpt-6.3-astra".into()),
            platform_tier: "high".into(),
            status: "active".into(),
            operator_weight: 10,
            routing_priority: 200,
            enabled_for_sale: true,
            notes: None,
        },
    )
    .await
    .unwrap();
    let cap_yc = save_provider_capability(
        &pg,
        &redis,
        None,
        UpsertProviderCapabilityInput {
            provider_account_id: pg_yuecheng.id.clone(),
            model_code: "gpt-6.3-astra".into(),
            endpoint_kind: "responses".into(),
            upstream_model: Some("gpt-6.3-astra".into()),
            enabled: true,
        },
    )
    .await
    .unwrap();
    let pa_yc = save_platform_access(
        &pg,
        &redis,
        None,
        UpsertPlatformAccessInput {
            provider_capability_id: cap_yc.id,
            model_code: "gpt-6.3-astra".into(),
            endpoint_kind: "responses".into(),
            upstream_model: Some("gpt-6.3-astra".into()),
            platform_tier: "mid".into(),
            status: "active".into(),
            operator_weight: 1,
            routing_priority: 100,
            enabled_for_sale: true,
            notes: None,
        },
    )
    .await
    .unwrap();

    let (bundle_id, key_id, codex_key_token) = provision_bundle_and_key(
        &pg,
        &redis,
        "codex-bundle",
        "codex-v016",
        &[pa_gpt.id.clone(), pa_yc.id.clone()],
    )
    .await;

    // Seed a historical audit row to verify migration + rollback never drop audit history.
    sqlx::query(
        r#"
        INSERT INTO gateway_request_audits (
          id, project_id, access_key_id, protocol_family, endpoint_kind, requested_model,
          status, response_id, created_at, updated_at
        ) VALUES (
          'ea1f5663-ad53-455f-b7ac-ecb5038bd468', 'platform-default-project', $1,
          'openai_responses', 'responses', 'gpt-6.3-astra', 'failed', 'resp_legacy_0', now(), now()
        )
        "#,
    )
    .bind(&key_id)
    .execute(&pg)
    .await
    .unwrap();

    // YAML has NEW valid vmjcv222 token + extra unauthorized providers (Keyruo, custom-api-7).
    let yaml_doc: RouteConfigYaml = serde_json::from_value(json!({
        "providers": [
            {
                "id": "chatgpt-yaml-pool",
                "label": "ChatGPT",
                "adapter": "openai_compatible",
                "protocol_family": "openai_responses",
                "base_url": base_url,
                "responses_path": "/responses",
                "supported_models": ["gpt-6.3-astra"],
                "credentials": [{
                    "id": "chatgpt-sha256-different-id",
                    "account_name": "vmjcv222@example.com",
                    "api_key": new_token,
                    "refresh_token": "rt-new-secret",
                    "expires_at": new_exp,
                    "headers": { "Chatgpt-Account-Id": "acct-vmjcv222" },
                    "supported_models": ["gpt-6.3-astra"],
                    "enabled": true
                }]
            },
            {
                "id": "custom-api-keyruo",
                "label": "Keyruo",
                "adapter": "openai_compatible",
                "protocol_family": "openai_responses",
                "base_url": base_url,
                "responses_path": "/responses",
                "api_key": "keyruo-unauthorized-key",
                "supported_models": ["gpt-6.3-astra"]
            },
            {
                "id": "custom-api-7",
                "label": "Custom 7",
                "adapter": "openai_compatible",
                "protocol_family": "openai_responses",
                "base_url": base_url,
                "responses_path": "/responses",
                "api_key": "custom7-unauthorized-key",
                "supported_models": ["gpt-6.3-astra"]
            }
        ],
        "model_routes": [{
            "pattern": "gpt-6.3-astra",
            "provider_ids": ["chatgpt-yaml-pool", "custom-api-keyruo", "custom-api-7"]
        }],
        "aliases": {}
    }))
    .unwrap();

    let dir = std::env::temp_dir().join(format!("gw-srv-reconcile-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let routes_file = dir.join("routes.yaml");
    std::fs::write(&routes_file, serde_yaml::to_string(&yaml_doc).unwrap()).unwrap();
    let state = build_server_state(
        &db_url,
        &redis_url,
        routes_file,
        dir.join("state"),
        "default",
    )
    .await;

    // 1. BEFORE reconciliation: PG ChatGPT token is expired (filtered with credential_token_expired),
    // yuecheng fails with 403, and YAML-only Keyruo / custom-api-7 MUST NOT be called!
    let (pre_status, pre_body) = send_post_json(
        &state,
        "/v1/responses",
        &codex_key_token,
        json!({"model":"gpt-6.3-astra","input":"ping","stream":true}),
    )
    .await;
    assert!(
        !pre_status.is_success(),
        "expected failure before reconcile: {pre_body}"
    );
    assert!(
        mock.recorded_calls()
            .iter()
            .all(|c| c.authorization != "Bearer keyruo-unauthorized-key"
                && c.authorization != "Bearer custom7-unauthorized-key"
                && c.authorization != format!("Bearer {new_token}")),
        "must never bypass PG authorization into YAML-only providers"
    );

    // Verify diagnostic rejection recorded expired PG credential in request_audits.
    let latest_trace: Value = sqlx::query_scalar(
        "SELECT route_trace FROM gateway_request_audits WHERE access_key_id = $1 AND id <> 'ea1f5663-ad53-455f-b7ac-ecb5038bd468' ORDER BY created_at DESC LIMIT 1",
    )
    .bind(&key_id)
    .fetch_one(&pg)
    .await
    .unwrap();
    assert_eq!(latest_trace["authoritySource"], "postgres_access_catalog");
    assert!(
        latest_trace["rejectedCandidates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["reason"] == "credential_token_expired" && r["stage"] == "credential_pool"),
        "expected credential_token_expired diagnostic in routeTrace: {latest_trace}"
    );

    // 2. Dry-run preview: secret-free, matches by Chatgpt-Account-Id, preserves PG-only account, does NOT expand bundles.
    let preview = preview_reconciliation(&pg, "default", &yaml_doc, &ReconcileRequest::default())
        .await
        .unwrap();
    let preview_json = serde_json::to_string(&preview).unwrap();
    assert!(
        !preview_json.contains(&new_token),
        "preview leaked new token"
    );
    assert!(
        !preview_json.contains(&old_token),
        "preview leaked old token"
    );
    assert!(
        !preview_json.contains("rt-new-secret"),
        "preview leaked refresh token"
    );
    assert!(preview.can_apply);
    assert!(!preview.bundle_permissions_expanded);
    assert_eq!(preview.counts.pg_only_accounts_preserved, 2); // yuecheng + pg_only
    assert_eq!(preview.counts.credentials_promote_yaml, 1);
    assert!(preview.pg_only_account_ids.contains(&pg_only.id));
    assert_eq!(
        preview.credentials[0].pg_credential_id.as_deref(),
        Some(pg_cred.id.as_str())
    );
    assert_eq!(
        preview.credentials[0].match_method,
        "verified_stable_identity"
    );

    // 3. Apply reconciliation atomically.
    let applied = apply_reconciliation(
        &pg,
        &redis,
        "default",
        &yaml_doc,
        &ReconcileRequest::default(),
    )
    .await
    .unwrap();
    let backup_id = applied.backup_id.clone().expect("backup id created");
    assert!(applied.resulting_revision_id.is_some());
    assert!(!applied.bundle_permissions_expanded);
    let vis = applied
        .access_key_visibility
        .iter()
        .find(|v| v.access_key_id == key_id)
        .unwrap();
    assert!(!vis
        .authorized_provider_ids
        .contains(&"custom-api-keyruo".to_string()));
    assert!(!vis
        .authorized_provider_ids
        .contains(&"custom-api-7".to_string()));

    // 4. AFTER reconciliation: exact same PG credential UUID now holds NEW token and serves real SSE 200 OK!
    let (post_status, post_body) = send_post_json(
        &state,
        "/v1/responses",
        &codex_key_token,
        json!({"model":"gpt-6.3-astra","input":"ping","stream":true}),
    )
    .await;
    assert_eq!(
        post_status,
        StatusCode::OK,
        "expected SSE 200 after reconcile: {post_body}"
    );
    assert!(
        post_body.contains("response.completed"),
        "expected SSE completion frame: {post_body}"
    );
    assert!(
        mock.recorded_calls()
            .iter()
            .any(|c| c.authorization == format!("Bearer {new_token}")),
        "upstream must receive the newly reconciled vmjcv222 token"
    );

    // 5. Repeat apply is idempotent (no duplicates, already_in_sync = true).
    let repeat = apply_reconciliation(
        &pg,
        &redis,
        "default",
        &yaml_doc,
        &ReconcileRequest::default(),
    )
    .await
    .unwrap();
    assert!(repeat.already_in_sync);
    let cred_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM gateway_provider_credentials WHERE provider_account_id = $1",
    )
    .bind(&pg_chatgpt.id)
    .fetch_one(&pg)
    .await
    .unwrap();
    assert_eq!(
        cred_count, 1,
        "reconciliation must never duplicate credentials"
    );

    // 6. Rollback restores pre-migration PG state while preserving historical audits & access keys.
    let old_label: String =
        sqlx::query_scalar("SELECT label FROM gateway_provider_accounts WHERE id = $1")
            .bind(&pg_chatgpt.id)
            .fetch_one(&pg)
            .await
            .unwrap();
    sqlx::query("UPDATE gateway_provider_accounts SET label = 'later edit' WHERE id = $1")
        .bind(&pg_chatgpt.id)
        .execute(&pg)
        .await
        .unwrap();
    assert!(rollback_reconciliation(&pg, &redis, "default", &backup_id)
        .await
        .is_err());
    sqlx::query(
        "UPDATE gateway_provider_accounts SET label = $2 WHERE id = $1 AND label = 'later edit'",
    )
    .bind(&pg_chatgpt.id)
    .bind(old_label)
    .execute(&pg)
    .await
    .unwrap();
    let added: String = sqlx::query_scalar(
        "INSERT INTO gateway_access_bundle_items (bundle_id, platform_access_id, created_at)
         SELECT $1, pa.id, now() FROM gateway_platform_access_catalog pa
         JOIN gateway_provider_capability_catalog pc ON pc.id = pa.provider_capability_id
         WHERE pc.provider_account_id = 'custom-api-7' LIMIT 1 RETURNING platform_access_id",
    )
    .bind(&bundle_id)
    .fetch_one(&pg)
    .await
    .unwrap();
    let conflict = rollback_reconciliation(&pg, &redis, "default", &backup_id)
        .await
        .unwrap_err();
    assert_eq!(
        conflict.code.as_deref(),
        Some("migration_rollback_conflict")
    );
    let removed = sqlx::query(
        "DELETE FROM gateway_access_bundle_items WHERE bundle_id = $1 AND platform_access_id = $2",
    )
    .bind(&bundle_id)
    .bind(added)
    .execute(&pg)
    .await
    .unwrap();
    assert_eq!(removed.rows_affected(), 1);
    let rb = rollback_reconciliation(&pg, &redis, "default", &backup_id)
        .await
        .unwrap();
    assert_eq!(rb.restored_accounts, 3);
    assert_eq!(rb.restored_credentials, 1);
    assert!(rollback_reconciliation(&pg, &redis, "default", &backup_id)
        .await
        .is_err());
    let audit_preserved: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM gateway_request_audits WHERE id = 'ea1f5663-ad53-455f-b7ac-ecb5038bd468')",
    )
    .fetch_one(&pg)
    .await
    .unwrap();
    assert!(
        audit_preserved,
        "rollback must preserve historical request audits"
    );

    server.abort();
    let _ = std::fs::remove_dir_all(&dir);
}
