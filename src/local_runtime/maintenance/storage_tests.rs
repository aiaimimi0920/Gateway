use crate::local_runtime::LocalRuntime;

#[tokio::test]
async fn aged_windows_are_independent_and_overlapping_rows_are_written_once() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let db = LocalRuntime::open(&root).await.unwrap();
    // Both the EXPLAIN prefix and statement are internal constants.
    let explain = format!("EXPLAIN QUERY PLAN {}", super::SLIM_AGED_AUDITS);
    let plan = sqlx::query_as::<_, (i64, i64, i64, String)>(sqlx::AssertSqlSafe(explain))
        .fetch_all(&db.pool)
        .await
        .unwrap();
    for index in ["audit_diagnostic_age", "audit_completed_trace_age"] {
        assert!(plan.iter().any(|p| p.3.contains(index)), "{plan:?}");
    }
    assert!(
        !plan.iter().any(|p| p.3.contains("SCAN request_audits")),
        "{plan:?}"
    );

    // The oldest row has only a profile to remove (Luma), the second only a
    // trace. The next 199 share both windows. Include real and JSON-null profiles.
    sqlx::raw_sql(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<302)
         INSERT INTO request_audits
         SELECT i, json_object(
             'providerAccountId','p','totalTokens',7,'analysisProfile',
             CASE WHEN i=3 THEN 'diagnostic' END,
             'routeTrace',json_object('selectedCandidate',json_object('providerLabel','sample'),
                                      'routeAttemptCount',2,'realCredentialRef','ref')),
                datetime('now','-8 days','+'||i||' seconds'),'completed','owner' FROM n;
         UPDATE request_audits SET payload=json_set(payload,'$.routeTrace.lumaReconciliation.state','pending') WHERE id='1';
         UPDATE request_audits SET payload=json_remove(payload,'$.analysisProfile') WHERE id='2';
         CREATE TABLE writes(id TEXT PRIMARY KEY);
         CREATE TRIGGER once_per_pass AFTER UPDATE ON request_audits BEGIN
             INSERT INTO writes VALUES(NEW.id); END;",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let snapshot = || {
        sqlx::query_as::<_, (i64, i64, i64, i64)>(
            "SELECT (SELECT count(*) FROM writes),
                sum(json_type(payload,'$.analysisProfile') IS NOT NULL),
                sum(json_type(payload,'$.routeTrace.selectedCandidate') IS NOT NULL),
                sum(json_extract(payload,'$.routeTrace.providerLabel') IS 'sample')
         FROM request_audits",
        )
        .fetch_one(&db.pool)
    };
    db.maintain().await.unwrap();
    assert_eq!(snapshot().await.unwrap(), (301, 101, 2, 300));
    let boundary: String = sqlx::query_scalar(
        "SELECT id FROM request_audits WHERE json_type(payload,'$.analysisProfile') IS NOT NULL
         ORDER BY julianday(created) LIMIT 1",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(boundary, "202");
    sqlx::query("DELETE FROM writes")
        .execute(&db.pool)
        .await
        .unwrap();
    db.maintain().await.unwrap();
    assert_eq!(snapshot().await.unwrap(), (101, 0, 1, 301));
    let pending: String = sqlx::query_scalar(
        "SELECT json_extract(payload,'$.routeTrace.lumaReconciliation.state') FROM request_audits WHERE id='1'",
    ).fetch_one(&db.pool).await.unwrap();
    assert_eq!(pending, "pending");
    let rollup: (i64, i64, i64) = sqlx::query_as(
        "SELECT request_count, success_count, total_tokens FROM local_audit_rollups WHERE credential_ref='ref'",
    ).fetch_one(&db.pool).await.unwrap();
    assert_eq!(rollup, (302, 302, 302 * 7));
    sqlx::query("DELETE FROM writes")
        .execute(&db.pool)
        .await
        .unwrap();
    db.maintain().await.unwrap();
    assert_eq!(snapshot().await.unwrap(), (0, 0, 1, 301));
    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn existing_nonincremental_database_stays_nonincremental() {
    use sqlx::{
        sqlite::{SqliteConnectOptions, SqliteConnection},
        Connection,
    };
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&root).unwrap();
    let options = SqliteConnectOptions::new()
        .filename(root.join("runtime.sqlite3"))
        .create_if_missing(true);
    let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::raw_sql("PRAGMA auto_vacuum=NONE; CREATE TABLE preserved(data); INSERT INTO preserved VALUES(zeroblob(4194304)); DELETE FROM preserved;")
        .execute(&mut conn).await.unwrap();
    conn.close().await.unwrap();
    let db = LocalRuntime::open(&root).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("PRAGMA auto_vacuum")
            .fetch_one(&db.pool)
            .await
            .unwrap(),
        0
    );
    let free = sqlx::query_scalar::<_, i64>("PRAGMA freelist_count")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert!(free > 0);
    db.maintain().await.unwrap();
    assert_eq!(
        free,
        sqlx::query_scalar::<_, i64>("PRAGMA freelist_count")
            .fetch_one(&db.pool)
            .await
            .unwrap()
    );
    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn bounded_slimming_preserves_payload_and_rollup_and_reclaims_pages() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let db = LocalRuntime::open(&root).await.unwrap();
    let scalar = |q| sqlx::query_scalar::<_, i64>(q).fetch_one(&db.pool);
    assert_eq!(scalar("PRAGMA auto_vacuum").await.unwrap(), 2);
    let payload = serde_json::json!({"providerAccountId":"p","resolvedModel":"r","requestedModel":"q",
        "modelAlias":"alias","routeTrace":{"realCredentialRef":"credential"},"promptTokens":9,
        "completionTokens":3,"totalTokens":12,"cacheReadInputTokens":1,"status":"completed",
        "created":"untouched","errorSummary":"unchanged","analysisProfile":{"body":"x".repeat(8192)}});
    sqlx::query("WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<202)
        INSERT INTO request_audits SELECT i,?,datetime('now',CASE i WHEN 201 THEN '-1 day' ELSE '-8 days' END),
        CASE i WHEN 202 THEN 'running' ELSE 'completed' END,? FROM n")
        .bind(payload.to_string()).bind(&db.owner).execute(&db.pool).await.unwrap();
    const SNAP: &str = "SELECT json_array(raw_provider_id,credential_ref,model,request_count,success_count,
        prompt_tokens,completion_tokens,total_tokens,cached_tokens,last_request) FROM local_audit_rollups";
    let before: String = sqlx::query_scalar(SNAP).fetch_one(&db.pool).await.unwrap();
    db.maintain().await.unwrap();
    assert_eq!(scalar("SELECT count(*) FROM request_audits WHERE json_type(payload,'$.analysisProfile') IS NULL").await.unwrap(),200);
    let remaining:String=sqlx::query_scalar("SELECT payload FROM request_audits WHERE json_type(payload,'$.analysisProfile') IS NULL LIMIT 1").fetch_one(&db.pool).await.unwrap();
    let mut expected = payload;
    expected.as_object_mut().unwrap().remove("analysisProfile");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&remaining).unwrap(),
        expected
    );
    db.maintain().await.unwrap();
    assert_eq!(scalar("SELECT count(*) FROM request_audits WHERE id IN ('201','202') AND json_type(payload,'$.analysisProfile') IS NOT NULL").await.unwrap(),2);
    assert_eq!(
        before,
        sqlx::query_scalar::<_, String>(SNAP)
            .fetch_one(&db.pool)
            .await
            .unwrap()
    );
    let free = scalar("PRAGMA freelist_count").await.unwrap();
    assert!(free > 64);
    db.maintain().await.unwrap();
    assert_eq!(free - scalar("PRAGMA freelist_count").await.unwrap(), 64);
    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn slims_aged_completed_route_traces_without_perturbing_audit_rollups() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let db = LocalRuntime::open(&root).await.unwrap();
    let rich_completed = serde_json::json!({
        "providerAccountId": "managed-openai",
        "resolvedModel": "gpt-5.4",
        "requestedModel": "gpt-6.1-sol",
        "promptTokens": 120,
        "completionTokens": 40,
        "totalTokens": 160,
        "status": "completed",
        "routeTrace": {
            "realCredentialRef": "cred-primary",
            "routeAttemptCount": 2,
            "networkTraffic": {"version":1,"automatic":false,
                "attempts":[{"requestWireBytes":42},{"requestWireBytes":128}]},
            "rejectedCandidates": [{"providerAccountId": "off", "reason": "account_disabled"}],
            "selectedCandidate": {
                "providerAccountId": "managed-openai",
                "providerLabel": "Managed OpenAI",
                "realCredentialRef": "cred-primary"
            }
        }
    });
    let luma_pending = serde_json::json!({
        "providerAccountId": "luma",
        "resolvedModel": "ray-2",
        "status": "completed",
        "routeTrace": {
            "realCredentialRef": "cred-luma",
            "lumaReconciliation": {"state": "pending"},
            "selectedCandidate": {"providerAccountId": "luma"}
        }
    });
    for (id, payload, age, status) in [
        ("old-completed", &rich_completed, "-9 days", "completed"),
        ("fresh-completed", &rich_completed, "-2 days", "completed"),
        ("old-failed", &rich_completed, "-9 days", "failed"),
        ("old-luma", &luma_pending, "-9 days", "completed"),
    ] {
        sqlx::query("INSERT INTO request_audits VALUES (?, ?, datetime('now', ?), ?, ?)")
            .bind(id)
            .bind(payload.to_string())
            .bind(age)
            .bind(status)
            .bind(&db.owner)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    const ROLLUP_SNAP: &str = "SELECT json_group_array(json_array(raw_provider_id,credential_ref,model,request_count,success_count,total_tokens))
        FROM (SELECT * FROM local_audit_rollups ORDER BY raw_provider_id, credential_ref, model)";
    let rollups_before: String = sqlx::query_scalar(ROLLUP_SNAP)
        .fetch_one(&db.pool)
        .await
        .unwrap();

    db.maintain().await.unwrap();

    let rollups_after: String = sqlx::query_scalar(ROLLUP_SNAP)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(rollups_before, rollups_after);

    let slimmed_raw: String =
        sqlx::query_scalar("SELECT payload FROM request_audits WHERE id = 'old-completed'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    let slimmed: serde_json::Value = serde_json::from_str(&slimmed_raw).unwrap();
    assert_eq!(
        slimmed["routeTrace"],
        serde_json::json!({
            "realCredentialRef": "cred-primary",
            "providerLabel": "Managed OpenAI",
            "routeAttemptCount": 2,
            "networkTraffic": rich_completed["routeTrace"]["networkTraffic"]
        })
    );

    for untouched_id in ["fresh-completed", "old-failed", "old-luma"] {
        let has_selected: Option<String> = sqlx::query_scalar(
            "SELECT json_type(payload, '$.routeTrace.selectedCandidate') FROM request_audits WHERE id = ?",
        )
        .bind(untouched_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(
            has_selected.as_deref(),
            Some("object"),
            "{untouched_id} must retain full routeTrace"
        );
    }

    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}
