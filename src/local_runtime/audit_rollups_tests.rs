use crate::db::{
    operator, request_audits::summarize_request_audit_rows,
    request_model_totals::load_local_retained_model_totals, CreateRequestAuditInput,
    FinalizeRequestAuditInput, GatewayRuntimeProviderIdentity, RequestAuditFilters,
};
use crate::local_runtime::LocalRuntime;
use serde_json::json;

fn audit_input(
    id: &str,
    provider: Option<&str>,
    model: Option<&str>,
    cred: Option<&str>,
) -> CreateRequestAuditInput {
    CreateRequestAuditInput {
        project_id: "proj".into(),
        api_key_id: None,
        user_credential_id: None,
        access_key_id: None,
        source_access_key_id: None,
        session_id: None,
        route_policy_id: None,
        provider_account_id: provider.map(str::to_owned),
        protocol_family: "openai".into(),
        endpoint_kind: "chat.completions".into(),
        requested_model: model.map(str::to_owned),
        resolved_model: None,
        model_alias: Some("fallback-alias".into()),
        stream: true,
        route_attempt_count: 1,
        response_id: id.into(),
        previous_response_id: None,
        route_trace: cred.map(|c| json!({ "realCredentialRef": c })),
    }
}

#[tokio::test]
async fn rollups_track_route_updates_deletes_backfill_and_match_summary() {
    let root = std::env::temp_dir().join(format!(
        "gateway-local-audit-rollups-{}",
        uuid::Uuid::new_v4()
    ));
    let db = LocalRuntime::open(&root).await.unwrap();

    // 1. Insert running request on provider-a, reroute to provider-b, then finalize completed.
    db.create_audit(audit_input(
        "r1",
        Some("provider-a"),
        Some("gpt-test"),
        Some("cred-1"),
    ))
    .await
    .unwrap();
    db.route_audit("r1", "provider-b", "gpt-resolved")
        .await
        .unwrap();
    db.finalize_audit(
        "r1",
        FinalizeRequestAuditInput {
            status: "completed".into(),
            client_disconnected: false,
            upstream_status: Some(200),
            duration_ms: 25,
            prompt_tokens: Some(120),
            completion_tokens: Some(80),
            total_tokens: None,
            cache_creation_input_tokens: Some(10),
            cache_read_input_tokens: Some(30),
            client_has_cache_control: false,
            auto_cache_applied: false,
            error_summary: None,
            access_key_id: None,
            source_access_key_id: None,
            session_id: None,
            route_policy_id: None,
            provider_account_id: Some("provider-b".into()),
            resolved_model: Some("gpt-resolved".into()),
            model_alias: None,
            route_attempt_count: 2,
            route_trace: Some(json!({ "realCredentialRef": "cred-2" })),
            response_id: Some("resp-1".into()),
        },
    )
    .await
    .unwrap();

    // 2. Insert a failed fallback-eligible request and an unattributed request.
    db.create_audit(audit_input(
        "r2",
        Some("provider-b"),
        Some("gpt-resolved"),
        Some("cred-2"),
    ))
    .await
    .unwrap();
    db.finalize_audit(
        "r2",
        FinalizeRequestAuditInput {
            status: "failed".into(),
            client_disconnected: false,
            upstream_status: Some(429),
            duration_ms: 8,
            prompt_tokens: Some(15),
            completion_tokens: Some(0),
            total_tokens: Some(15),
            cache_creation_input_tokens: None,
            cache_read_input_tokens: None,
            client_has_cache_control: false,
            auto_cache_applied: false,
            error_summary: Some("rate limited".into()),
            access_key_id: None,
            source_access_key_id: None,
            session_id: None,
            route_policy_id: None,
            provider_account_id: Some("provider-b".into()),
            resolved_model: Some("gpt-resolved".into()),
            model_alias: None,
            route_attempt_count: 1,
            route_trace: Some(json!({
                "realCredentialRef": "cred-2",
                "errorCode": "rate_limit_exceeded",
                "fallbackEligible": true
            })),
            response_id: Some("resp-2".into()),
        },
    )
    .await
    .unwrap();
    db.create_audit(audit_input("r3", None, None, None))
        .await
        .unwrap();

    let totals = load_local_retained_model_totals(&db).await.unwrap();
    assert_eq!(totals.len(), 1);
    assert_eq!(totals[0].provider_account_id, "provider-b");
    assert_eq!(totals[0].credential_ref.as_deref(), Some("cred-2"));
    assert_eq!(totals[0].model, "gpt-resolved");
    assert_eq!((totals[0].request_count, totals[0].success_count), (2, 1));

    let identities = vec![GatewayRuntimeProviderIdentity {
        id: "provider-b".into(),
        label: "B".into(),
        status: "active".into(),
        adapter: "openai_compatible".into(),
        protocol_family: "openai".into(),
        supported_models: vec!["gpt-resolved".into()],
    }];
    let cost = operator::get_local_cost_overview(&db, &identities)
        .await
        .unwrap();
    assert_eq!(cost.summary.total_requests, 2);
    assert_eq!(cost.summary.total_tokens, 215);
    assert_eq!(cost.provider_buckets[0].models[0].cached_tokens, 40);

    // Filters order by the stored creation column, but summaries use the payload DTO.
    sqlx::query("UPDATE request_audits SET created='2460310.5', payload=json_set(payload,
        '$.resolvedModel',char(9),'$.requestedModel',' fallback ','$.createdAt','2024-01-01T00:01:00Z')
        WHERE id='r2'").execute(&db.pool).await.unwrap();
    let date = RequestAuditFilters {
        created_from: Some("2023-12-31T23:59:59.999999999Z".into()),
        created_to: Some("2024-01-01T14:00:00+14:00".into()),
        ..Default::default()
    };
    assert_eq!(db.list_audits(&date).await.unwrap().len(), 1);
    db.list_audits(&RequestAuditFilters {
        created_to: Some("9999-12-31T23:59:59Z".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    // 3. Verify `summarize_audits` matches `summarize_request_audit_rows` bit-for-bit.
    let filters = RequestAuditFilters::default();
    let expected_summary = summarize_request_audit_rows(&db.list_audits(&filters).await.unwrap());
    let fast_summary = db.summarize_audits(&filters).await.unwrap();
    assert_eq!(
        serde_json::to_value(&fast_summary).unwrap(),
        serde_json::to_value(&expected_summary).unwrap()
    );

    let snapshot = root.join("round2-snapshot.sqlite3");
    db.create_audit(audit_input("running-backup", Some("keep"), None, None))
        .await
        .unwrap();
    db.backup_database(&snapshot).await.unwrap();
    let copied = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(&snapshot),
    )
    .await
    .unwrap();
    let remaining: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM request_audits),(SELECT count(*) FROM local_audit_rollups)",
    )
    .fetch_one(&copied)
    .await
    .unwrap();
    assert_eq!(remaining, (2, 1));
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT raw_provider_id FROM local_audit_rollups")
            .fetch_one(&copied)
            .await
            .unwrap(),
        "keep"
    );
    copied.close().await;
    sqlx::query("DELETE FROM request_audits WHERE id='running-backup'")
        .execute(&db.pool)
        .await
        .unwrap();
    // Lost trigger, unchanged row count and intact marker: a stale aggregate must not survive.
    sqlx::raw_sql("DROP TRIGGER audit_rollups_delta;
        UPDATE request_audits SET created=strftime('%Y-%m-%dT%H:%M:%SZ','now'),status='completed',payload=json_set(payload,'$.promptTokens',25) WHERE id='r2';")
        .execute(&db.pool)
        .await
        .unwrap();
    db.close().await;

    let reopened = LocalRuntime::open(&root).await.unwrap();
    let healed: (i64, i64, i64) = sqlx::query_as(
        "SELECT sum(request_count),sum(success_count),sum(prompt_tokens) FROM local_audit_rollups",
    )
    .fetch_one(&reopened.pool)
    .await
    .unwrap();
    assert_eq!(healed, (2, 2, 145));

    // 5. Verify DELETE trigger updates `last_request` and removes zero-count buckets.
    sqlx::query("DELETE FROM request_audits WHERE id = 'r2'")
        .execute(&reopened.pool)
        .await
        .unwrap();
    let after_del = load_local_retained_model_totals(&reopened).await.unwrap();
    assert_eq!(
        (after_del[0].request_count, after_del[0].success_count),
        (1, 1)
    );

    // 6. Verify query plans use composite/status indexes without a Temp B-Tree sort.
    let plan: Vec<(i64, i64, i64, String)> = sqlx::query_as(
        "EXPLAIN QUERY PLAN SELECT payload FROM request_audits WHERE 1 = 1 AND json_extract(payload,'$.status') = 'completed' ORDER BY created DESC, id DESC LIMIT 200",
    )
    .fetch_all(&reopened.pool)
    .await
    .unwrap();
    assert!(
        plan.iter()
            .any(|p| p.3.contains("audit_payload_status_recent")),
        "{plan:?}"
    );
    assert!(
        !plan.iter().any(|p| p.3.contains("TEMP B-TREE")),
        "{plan:?}"
    );

    reopened.close().await;
    crate::local_runtime::test_support::remove_test_root(&root).await;
}

#[tokio::test]
async fn rollups_preserve_legacy_cost_coercion_and_latest_surviving_key() {
    let root = std::env::temp_dir().join(format!(
        "gateway-local-rollup-compat-{}",
        uuid::Uuid::new_v4()
    ));
    let db = LocalRuntime::open(&root).await.unwrap();
    for (id, created) in [("older", "2026-01-01"), ("latest", "2026-01-02")] {
        db.create_audit(audit_input(id, Some(" p "), None, None))
            .await
            .unwrap();
        sqlx::query("UPDATE request_audits SET created=?,payload=json_set(payload,'$.promptTokens','1.5','$.routeTrace',json_object('realCredentialRef',7)) WHERE id=?")
            .bind(created).bind(id).execute(&db.pool).await.unwrap();
    }
    // Original SUM produces a REAL here. Compare the typed source result, not a
    // per-row INTEGER cast (which would incorrectly report two).
    let source = sqlx::query_scalar::<_, i64>(
        "SELECT sum(json_extract(payload,'$.promptTokens')) FROM request_audits",
    )
    .fetch_one(&db.pool)
    .await;
    let ids = [GatewayRuntimeProviderIdentity {
        id: " p ".into(),
        label: "P".into(),
        status: "active".into(),
        adapter: "openai_compatible".into(),
        protocol_family: "openai".into(),
        supported_models: vec![],
    }];
    let costs = operator::get_local_cost_overview(&db, &ids).await;
    match source {
        Ok(expected) => assert_eq!(costs.unwrap().summary.total_tokens, expected),
        Err(_) => assert!(costs.is_err()),
    }
    sqlx::query("UPDATE request_audits SET created='2025-12-31' WHERE id='latest'")
        .execute(&db.pool)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT last_request FROM local_audit_rollups")
            .fetch_one(&db.read_pool)
            .await
            .unwrap(),
        "2026-01-01"
    );
    sqlx::query("UPDATE request_audits SET created='2026-01-02',payload=json_set(payload,'$.providerAccountId',7) WHERE id='latest'")
        .execute(&db.pool).await.unwrap();
    let groups:Vec<(String,String,String)>=sqlx::query_as("SELECT raw_provider_id,credential_ref,last_request FROM local_audit_rollups ORDER BY raw_provider_id").fetch_all(&db.pool).await.unwrap();
    assert_eq!(
        groups,
        vec![
            (" p ".into(), "".into(), "2026-01-01".into()),
            ("7".into(), "".into(), "2026-01-02".into())
        ]
    );
    sqlx::query("UPDATE request_audits SET payload=json_remove(payload,'$.providerAccountId') WHERE id='latest'")
        .execute(&db.pool).await.unwrap();
    let totals = load_local_retained_model_totals(&db).await.unwrap();
    assert_eq!(
        (
            totals.len(),
            totals[0].provider_account_id.as_str(),
            totals[0].credential_ref.as_ref()
        ),
        (1, "p", None)
    );
    db.close().await;
    crate::local_runtime::test_support::remove_test_root(&root).await;
}
