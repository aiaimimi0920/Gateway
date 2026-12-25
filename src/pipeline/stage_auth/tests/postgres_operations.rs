//! Standalone operations contract against the deployed PostgreSQL schema, without an upstream.
use super::{make_request, make_state_with_key, run, PipelineContext};
use crate::auth::{project_api_key::ProjectApiKeyAdapter, user_credential::UserCredentialAdapter};
use crate::db::{self, RequestAuditFilters};
use crate::pipeline::stage_finalize::{begin_request_audit, run_non_json_success};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::sync::Arc;

async fn fixture() -> sqlx::PgPool {
    let options: PgConnectOptions = std::env::var("GATEWAY_OPERATIONS_TEST_DATABASE_URL")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(options.get_host(), "127.0.0.1");
    assert_eq!(options.get_database(), Some("gateway_operations_fixture"));
    assert_ne!(options.get_port(), 5432);
    let run_id = std::env::var("GATEWAY_OPERATIONS_TEST_RUN_ID").unwrap();
    assert_eq!(run_id.len(), 32);
    assert!(run_id.bytes().all(|c| c.is_ascii_hexdigit()));
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await
        .unwrap();
    let guard: String = sqlx::query_scalar("SELECT run_id FROM public.operations_fixture_guard")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(guard, run_id);
    pool
}

#[tokio::test]
#[ignore = "requires tools/check-operations-postgres.ps1 isolated PostgreSQL fixture"]
async fn authenticated_requests_reach_operations_with_their_actual_identities() {
    let pg = fixture().await;
    sqlx::query(
        "INSERT INTO gateway_user_credentials
         (id,user_id,project_id,credential_key,credential_type,status,expires_at,scope)
         VALUES ('legacy-id','user','platform-default-project','gw-user-migrated',
                 'user','active',now() + interval '1 hour','[]')",
    )
    .execute(&pg)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO gateway_access_keys
         (id,owner_type,owner_id,resolved_project_id,resolved_tenant_id,key_kind,status,
          public_key_prefix,display_name,external_key,legacy_user_credential_id,created_at,updated_at)
         SELECT id,owner_type,'user','platform-default-project','platform-default-tenant',
                'normal','active',prefix,id,external_key,legacy_id,now(),now()
         FROM (VALUES ('new-key','user','gw-user','gw-user-new',NULL),
                      ('migrated-key','user','gw-user','gw-user-migrated','legacy-id'),
                      ('project-key','project','neuro',NULL,NULL))
         AS keys(id,owner_type,prefix,external_key,legacy_id)",
    )
    .execute(&pg)
    .await
    .unwrap();

    let mut state = make_state_with_key(vec![], Some("fixture-shared".into()));
    let app = Arc::get_mut(&mut state).unwrap();
    app.pg_pool = Some(pg.clone());
    app.auth_adapters = vec![
        Box::new(ProjectApiKeyAdapter::new(
            pg.clone(),
            "fixture-signing".into(),
        )),
        Box::new(UserCredentialAdapter::new(
            app.redis_pool.clone(),
            Some(pg.clone()),
        )),
    ];
    let project_key = crate::gateway_api_key::build_gateway_project_api_key(
        "project-key",
        "platform-default-project",
        "platform-default-tenant",
        "fixture-signing",
    );
    for (token, access, legacy, api) in [
        ("gw-user-new", Some("new-key"), None, None),
        (
            "gw-user-migrated",
            Some("migrated-key"),
            Some("legacy-id"),
            None,
        ),
        (project_key.as_str(), Some("project-key"), None, None),
        ("fixture-shared", None, None, Some("gateway-key")),
    ] {
        let mut ctx = PipelineContext::new(make_request(), Some(token.into()));
        run(&mut ctx, &state).await.unwrap();
        begin_request_audit(&mut ctx, &state).await;
        if token.starts_with("gw-user-") {
            assert_eq!(ctx.credential_ref.as_deref(), access);
        }
        let id = ctx
            .request_audit_id
            .as_deref()
            .expect("audit insert failed");
        ctx.note_provider_attempt("route-file-provider");
        run_non_json_success(&ctx, &state).await;

        let filters = RequestAuditFilters {
            access_key_id: access.map(str::to_owned),
            api_key_id: api.map(str::to_owned),
            ..Default::default()
        };
        let (rows, count) = db::list_request_audits_page(&pg, &filters, 0)
            .await
            .unwrap();
        assert_eq!(count, 1);
        let row = &rows[0];
        assert_eq!(row.id, id);
        assert_eq!(row.status, "completed");
        assert_eq!(
            row.provider_account_id.as_deref(),
            Some("route-file-provider")
        );
        assert_eq!(row.access_key_id.as_deref(), access);
        assert_eq!(row.user_credential_id.as_deref(), legacy);
        assert_eq!(row.api_key_id.as_deref(), api);
        assert!(!serde_json::to_string(row).unwrap().contains(token));
    }
    let summary = db::summarize_request_audits(&pg, &RequestAuditFilters::default())
        .await
        .unwrap();
    assert_eq!(summary.total_requests, 4);
    assert_eq!(summary.completed_count, 4);
    assert_eq!(summary.provider_accounts.len(), 1);
    assert_eq!(summary.provider_accounts[0].completed_count, 4);
}

#[tokio::test]
#[ignore = "requires tools/check-operations-postgres.ps1 isolated PostgreSQL fixture"]
async fn usage_summary_handles_empty_and_populated_bigint_buckets() {
    let pg = fixture().await;
    let empty = db::summarize_usage_aggregates(&pg, 7).await.unwrap();
    assert_eq!(empty.queue_depth, 7);
    assert_eq!(empty.recent_request_count, 0);
    assert_eq!(empty.recent_failure_count, 0);
    assert_eq!(empty.recent_total_tokens, 0);
    sqlx::query(
        "INSERT INTO gateway_usage_aggregates
         (bucket_start,project_id,user_id,provider,provider_credential_ref,model,
          request_count,failure_count,total_tokens)
         SELECT now() - age,'platform-default-project','user','provider','ref','model',
                requests,failures,tokens
         FROM (VALUES (interval '1 hour',4,1,2147483647),
                      (interval '2 hours',2,1,5),
                      (interval '25 hours',10,3,100)) AS buckets(age,requests,failures,tokens)",
    )
    .execute(&pg)
    .await
    .unwrap();
    let summary = db::summarize_usage_aggregates(&pg, 0).await.unwrap();
    assert_eq!(summary.recent_request_count, 6);
    assert_eq!(summary.recent_failure_count, 2);
    assert_eq!(summary.recent_total_tokens, 2_147_483_652);
}
