//! Real periodic worker and durable schedule slots for the two dedicated text probe owners.
use super::{start_provider_credential_probe_scheduler, sweep_scheduled_provider_credentials_once};
use crate::{
    db,
    protocol::{commandcode, sap_aicore},
    provider_runtime::test_store,
    state::AppState,
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{json, Value};
use std::{path::Path, sync::Arc, time::Duration};
mod fixture;
#[path = "../protocol/sap_aicore/wire_tests/peer.rs"]
mod peer;
#[path = "../../tests/console_contract_support/mod.rs"]
mod support;
use fixture::{document, native, Fixture};

#[test]
fn test_store_idle_named_slot_needs_no_writer_and_due_claim_has_one_winner() {
    fixture::run(slot_contention);
}

async fn slot_contention() {
    let peer = peer::Peer::new("chat", false, false, 200).await;
    let root = std::env::temp_dir().join(format!("test-store-idle-{}", uuid::Uuid::new_v4()));
    let fixture = Fixture::new(&peer, &root, document(true)).await;
    let state = fixture.state();
    let claim = |plan| test_store::claim(state, "cmd", "cmd-active", 1, plan);
    let (a, b) = tokio::join!(claim(Some("named")), claim(Some("named")));
    assert_ne!(a.unwrap(), b.unwrap());
    assert!(claim(None).await.unwrap(), "default slot is independent");
    let local = state.local_runtime.as_ref().unwrap();
    let mut writer = local.pool.begin().await.unwrap();
    sqlx::query("UPDATE credential_test_slots SET next=next")
        .execute(&mut *writer)
        .await
        .unwrap();
    let skipped = tokio::time::timeout(Duration::from_secs(2), claim(Some("named")))
        .await
        .expect("idle read must finish with SQLite writer held")
        .unwrap();
    assert!(!skipped);
    writer.rollback().await.unwrap();
    sqlx::query("UPDATE credential_test_slots SET next=?")
        .bind(time::OffsetDateTime::now_utc().unix_timestamp())
        .execute(&local.pool)
        .await
        .unwrap();
    assert!(claim(Some("named")).await.unwrap(), "due at equality");
    local.read_pool.close().await;
    local.pool.close().await;
    drop(fixture);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn commandcode_sap_scheduler_real_ticks_persist_independent_plans_and_restart_slots() {
    fixture::run(real_ticks);
}
async fn real_ticks() {
    Box::pin(async {
        let peer = peer::Peer::new("chat", false, false, 200).await;
        let root = std::env::temp_dir().join(format!("product-schedule-{}", uuid::Uuid::new_v4()));
        let f = Fixture::new(&peer, &root, document(true)).await;
        // Establish all four durable slots before starting the timer. If the startup
        // sweep owns the timer too, sequential claims can land in different seconds;
        // one plan can legitimately reach its third run before another's second.
        let sweep = || {
            with_origin(
                &peer.origin,
                sweep_scheduled_provider_credentials_once(f.state()),
            )
        };
        let initial = sweep().await.unwrap();
        assert_eq!(initial.due_count, 4);
        assert_eq!(initial.passed_count, 4);
        f.assert_audits(4, "completed", Some(5)).await;
        assert_eq!(peer.calls.lock().unwrap().len(), 4);
        assert_results(f.state(), "passed").await;
        let skipped = sweep().await.unwrap();
        assert_eq!(skipped.due_count, 0);
        assert_eq!(skipped.skipped_count, 6);
        let first_slots = f.slots().await;
        assert_eq!(first_slots.len(), 4);
        // Exercise the real 60-second timer, wall clock, loopback and SQL without
        // rewriting slot timestamps or injecting a shorter production interval.
        let worker = Box::pin(with_origin(
            &peer.origin,
            start_provider_credential_probe_scheduler(f.state().clone()),
        ));
        let observe = async {
            f.wait_audits(8).await;
            f.state().shutdown.request("scheduler-contract-finished");
        };
        tokio::time::timeout(Duration::from_secs(135), async {
            tokio::join!(worker, observe);
        })
        .await
        .expect("periodic worker did not execute a due round or stop");
        assert_eq!(peer.calls.lock().unwrap().len(), 8);
        f.assert_audits(8, "completed", Some(5)).await;
        assert_wire(&peer, 8);
        // Both plan keys for SAP share the existing token cache, not parallel token owners.
        assert_eq!(peer.oauth.lock().unwrap().len(), 1);
        let saved_slots = f.slots().await;
        assert_eq!(saved_slots.len(), 4);
        for ((first_id, first_due), (saved_id, saved_due)) in first_slots.iter().zip(&saved_slots) {
            assert_eq!(first_id, saved_id);
            assert!(*saved_due >= *first_due + 60, "{saved_id}: slot ran early");
        }
        f.close().await;
        let restarted = Fixture::new(&peer, &root, document(true)).await;
        assert_results(restarted.state(), "passed").await;
        // Different plans can straddle a clock second and mature on different timer ticks.
        // Compare durable slots directly: a legitimately due plan is not a restart reset.
        assert_eq!(
            restarted.slots().await,
            saved_slots,
            "restart must not reset persisted interval slots"
        );
        assert_eq!(peer.calls.lock().unwrap().len(), 8);
        restarted.close().await;
        peer.stop().await;
    })
    .await;
}

#[test]
fn commandcode_sap_scheduler_failure_is_saved_without_replay_or_false_usage() {
    fixture::run(failure);
}
async fn failure() {
    Box::pin(async {
        let peer = peer::Peer::new("chat", false, false, 401).await;
        let root =
            std::env::temp_dir().join(format!("product-schedule-failure-{}", uuid::Uuid::new_v4()));
        let f = Fixture::new(&peer, &root, document(true)).await;
        let summary = with_origin(
            &peer.origin,
            sweep_scheduled_provider_credentials_once(f.state()),
        )
        .await
        .unwrap();
        assert_eq!(
            (
                summary.scheduled_count,
                summary.due_count,
                summary.failed_count
            ),
            (6, 4, 4)
        );
        assert_eq!(summary.passed_count, 0);
        assert_results(f.state(), "failed").await;
        f.assert_audits(4, "failed", None).await;
        let again = with_origin(
            &peer.origin,
            sweep_scheduled_provider_credentials_once(f.state()),
        )
        .await
        .unwrap();
        assert_eq!(again.due_count, 0);
        assert_wire(&peer, 4);
        f.close().await;
        peer.stop().await;
    })
    .await;
}

#[test]
fn commandcode_sap_scheduler_disabled_policies_and_shutdown_never_generate() {
    fixture::run(disabled);
}
async fn disabled() {
    Box::pin(async {
        let peer = peer::Peer::new("chat", false, false, 200).await;
        let root =
            std::env::temp_dir().join(format!("product-schedule-off-{}", uuid::Uuid::new_v4()));
        let f = Fixture::new(&peer, &root, document(false)).await;
        let summary = sweep_scheduled_provider_credentials_once(f.state())
            .await
            .unwrap();
        assert_eq!(summary.scheduled_count, 0);
        f.close().await;
        let f = Fixture::new(&peer, &root, document(true)).await;
        f.state().shutdown.request("already-stopped");
        tokio::time::timeout(
            Duration::from_secs(2),
            start_provider_credential_probe_scheduler(f.state().clone()),
        )
        .await
        .unwrap();
        assert!(peer.calls.lock().unwrap().is_empty());
        assert!(peer.oauth.lock().unwrap().is_empty());
        f.assert_audits(0, "completed", None).await;
        f.close().await;
        peer.stop().await;
    })
    .await;
}

async fn with_origin<T>(origin: &str, task: impl std::future::Future<Output = T>) -> T {
    commandcode::test_support::origin(
        origin.into(),
        sap_aicore::test_support::origin(origin.into(), task),
    )
    .await
}

async fn assert_results(state: &AppState, status: &str) {
    for provider in ["cmd", "sap"] {
        let active = format!("{provider}-active");
        let disabled = format!("{provider}-disabled");
        let off = format!("{provider}-off");
        for plan in [None, Some("named")] {
            let results = test_store::read_many(state, provider, &[active.as_str()], plan)
                .await
                .unwrap();
            assert_eq!(results.len(), 1);
            let raw = serde_json::to_value(&results[0]).unwrap();
            assert_eq!(raw["status"], status);
            let assessment = results[0].assessment.as_ref().unwrap();
            assert_eq!(assessment.mode, "automatic");
            assert_eq!(assessment.plan_id.as_deref(), plan);
            assert_eq!(
                assessment.policy_source,
                if plan.is_some() {
                    "plan:named"
                } else {
                    "account"
                }
            );
            assert_eq!(assessment.cases.len(), 1);
            assert_eq!(
                assessment.cases[0].correct,
                if status == "passed" { Some(true) } else { None }
            );
            for secret in [
                "synthetic-command-key",
                "synthetic-sap-secret",
                "synthetic-sap-access",
                "synthetic-private-error",
            ] {
                assert!(!raw.to_string().contains(secret));
            }
        }
        assert!(
            test_store::read_many(state, provider, &[disabled.as_str(), off.as_str()], None)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

fn assert_wire(peer: &peer::Peer, count: usize) {
    let calls = peer.calls.lock().unwrap();
    assert_eq!(calls.len(), count);
    for (path, headers, body) in calls.iter() {
        let sap = path.starts_with("/v2/inference/");
        assert_eq!(
            path,
            if sap {
                "/v2/inference/deployments/deployment1/chat/completions?api-version=2024-10-21"
            } else {
                "/provider/v1/chat/completions"
            }
        );
        assert_eq!(
            headers["authorization"],
            if sap {
                "Bearer synthetic-sap-access"
            } else {
                "Bearer synthetic-command-key"
            }
        );
        if sap {
            // SAP selects its model by the validated deployment URL, not a JSON model field.
            assert!(body.get("model").is_none());
        } else {
            assert_eq!(body["model"], "command-model");
        }
        assert_eq!(body["stream"], false);
        assert_eq!(body["messages"][0]["content"], "only OK");
        assert!(!headers.contains_key("cookie"));
    }
}
