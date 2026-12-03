use crate::local_runtime::LocalRuntime;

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
