//! Guarded PG fixture only: a waiting CAS must recheck the committed physical row version.
use neuro_gateway::db::{
    self,
    provider_credential_model_states::recovery::{self, ModelHealthRecovery},
};
use sqlx::{PgConnection, PgPool};
use std::time::Duration;

pub async fn concurrent_creation_contract(pool: &PgPool) {
    use std::sync::Arc;
    use tokio::{sync::Barrier, task::JoinSet};

    let identity = db::RecordCredentialModelSuccessInput {
        provider_account_id: "concurrent".into(),
        provider_credential_id: Some("selected".into()),
        provider_credential_ref: Some("route".into()),
        protocol_profile: Some("openai_compatible_generic".into()),
        model: "first-use".into(),
    };
    // Both the primary and composite keys are populated. The first creator
    // must not lose the penalty, even when other inserts race with it.
    let failure = db::RecordCredentialModelFailureInput {
        provider_account_id: identity.provider_account_id.clone(),
        provider_credential_id: identity.provider_credential_id.clone(),
        provider_credential_ref: identity.provider_credential_ref.clone(),
        protocol_profile: identity.protocol_profile.clone(),
        model: identity.model.clone(),
        upstream_status: Some(429),
        upstream_retry_after_ms: Some(1000),
        error_message: Some("rate limit".into()),
        classification: neuro_gateway::provider_failure::classify_provider_failure(
            Some(429),
            None,
            Some("rate limit"),
        ),
    };
    const N: usize = 16;
    let mut tasks = JoinSet::new();
    let gate = Arc::new(Barrier::new(N));
    for _ in 0..N {
        let (pool, failure, gate) = (pool.clone(), failure.clone(), gate.clone());
        tasks.spawn(async move {
            gate.wait().await;
            db::record_provider_credential_model_failure(&pool, failure)
                .await
                .unwrap()
                .unwrap()
        });
    }
    let mut counts = Vec::new();
    while let Some(row) = tasks.join_next().await {
        let row = row.unwrap();
        assert_eq!(row.last_upstream_status, Some(429));
        assert!(row.last_failure_at.is_some() && row.last_success_at.is_none());
        counts.push(row.failure_count);
    }
    counts.sort_unstable();
    assert_eq!(counts, (1..=N as i32).collect::<Vec<_>>());
    let cleared = db::record_provider_credential_model_success(pool, identity.clone())
        .await
        .unwrap();
    assert_eq!(cleared.failure_count, 0);
    assert!(cleared.last_failure_at.is_some() && cleared.last_success_at.is_some());
    assert!(cleared.last_upstream_status.is_none() && cleared.cooldown_until.is_none());

    // Only one recovery is allowed to create the row from a shared absent snapshot.
    let another = db::RecordCredentialModelSuccessInput {
        model: "recovery-first-use".into(),
        ..identity
    };
    let snapshot = Arc::new(recovery::snapshot(pool, another).await.unwrap());
    let mut recovery_tasks = JoinSet::new();
    for _ in 0..N {
        let (pool, snapshot, gate) = (pool.clone(), snapshot.clone(), gate.clone());
        recovery_tasks.spawn(async move {
            gate.wait().await;
            recovery::apply(&pool, &snapshot, None).await.unwrap()
        });
    }
    let mut applied = 0;
    while let Some(result) = recovery_tasks.join_next().await {
        match result.unwrap() {
            ModelHealthRecovery::Applied => applied += 1,
            ModelHealthRecovery::StaleHealth => {}
            other => panic!("unexpected recovery outcome {other:?}"),
        }
    }
    assert_eq!(applied, 1);
}

pub async fn waiting_writer_contract(pool: &PgPool, admin: &mut PgConnection) {
    let identity = db::RecordCredentialModelSuccessInput {
        provider_account_id: "pg-cas-writer".into(),
        provider_credential_id: None,
        provider_credential_ref: Some("one".into()),
        protocol_profile: Some("openai_compatible_generic".into()),
        model: "model".into(),
    };
    let row = db::record_provider_credential_model_success(pool, identity.clone())
        .await
        .unwrap();
    let expected = recovery::snapshot(pool, identity.clone()).await.unwrap();
    let mut writer = pool.begin().await.unwrap();
    let writer_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *writer)
        .await
        .unwrap();
    // Same timestamp and same visible fields, but a different physical version.
    sqlx::query(
        "UPDATE gateway_provider_credential_model_states SET status = status WHERE id = $1",
    )
    .bind(&row.id)
    .execute(&mut *writer)
    .await
    .unwrap();
    let reader_pool = pool.clone();
    let mut reader =
        tokio::spawn(async move { recovery::apply(&reader_pool, &expected, None).await });
    let waiting =
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE datname = current_database()
                 AND $1 = ANY(pg_blocking_pids(pid)))")
                .bind(writer_pid).fetch_one(&mut *admin).await.unwrap();
                if blocked {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
    if waiting.is_err() {
        reader.abort();
        let _ = reader.await;
        writer.rollback().await.unwrap();
        panic!("conditional recovery did not wait for the owned row writer");
    }
    writer.commit().await.unwrap();
    let result = tokio::time::timeout(Duration::from_secs(10), &mut reader).await;
    if result.is_err() {
        reader.abort();
        let _ = reader.await;
        panic!("conditional recovery did not complete after writer commit");
    }
    assert_eq!(
        result.unwrap().unwrap().unwrap(),
        ModelHealthRecovery::StaleHealth
    );
    let current = db::list_provider_credential_model_states(
        pool,
        db::CredentialModelStateFilters {
            provider_account_id: Some(identity.provider_account_id),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].updated_at, row.updated_at);
}
