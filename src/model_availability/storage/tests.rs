use super::*;
use crate::routing::config::RouteConfigStore;

#[test]
fn mapped_names_are_classified_by_their_targets() {
    let doc = serde_json::from_value(serde_json::json!({
        "providers":[{"id":"fixture","base_url":"https://example.invalid","api_key":"fixture",
            "model_map":{"dialog-alpha":"glm-5.2", "gpt-5.4":"gpt-image-2"},
            "supported_models":["glm-5.2", "gpt-image-2"]}],
        "model_routes":[]
    }))
    .unwrap();
    let route = RouteConfigStore::from_document(doc).unwrap().snapshot();
    assert!(route.availability_catalog().contains("dialog-alpha"));
    assert!(!route.availability_catalog().contains("gpt-5.4"));
}

#[tokio::test]
async fn single_flight_persistence_and_user_recovery_beats_stale_probe() {
    let root = std::env::temp_dir().join(format!(
        "gateway-local-availability-{}",
        uuid::Uuid::new_v4()
    ));
    let local = LocalRuntime::open(&root).await.unwrap();
    let doc = serde_json::from_value(serde_json::json!({
        "providers":[{"id":"fixture","base_url":"https://example.invalid","api_key":"fixture",
            "supported_models":["智谱/GLM-5.2","glm-5.2","gpt-image-2"]}],
        "model_routes":[]
    }))
    .unwrap();
    let route = RouteConfigStore::from_document(doc).unwrap().snapshot();
    let ticket = claim(&local, &route).await.unwrap().unwrap();
    assert_eq!(ticket.id, "glm-5.2");
    assert!(claim(&local, &route).await.unwrap().is_none());
    finish(&local, &ticket.id, now(), None, Some((true, true)))
        .await
        .unwrap();
    finish(
        &local,
        &ticket.id,
        ticket.started,
        Some(&ticket.token),
        Some((false, false)),
    )
    .await
    .unwrap();
    assert!(claim(&local, &route).await.unwrap().is_none());
    assert!(
        views(&local, &route).await.unwrap()[&ticket.id]
            .record
            .via_fallback
    );
    finish(
        &local,
        &ticket.id,
        now() - 90000,
        None,
        Some((false, false)),
    )
    .await
    .unwrap();
    let day = claim(&local, &route).await.unwrap().unwrap();
    finish(
        &local,
        &day.id,
        day.started,
        Some(&day.token),
        Some((false, false)),
    )
    .await
    .unwrap();
    local.close().await;
    let local = LocalRuntime::open(&root).await.unwrap();
    let r = views(&local, &route).await.unwrap()[&day.id].record;
    assert!(r.hidden);
    assert_eq!(r.next_at, Some(day.started + 86400));
    finish(&local, &day.id, now(), None, Some((true, false)))
        .await
        .unwrap();
    let r = views(&local, &route).await.unwrap()[&day.id].record;
    assert!(!r.hidden && r.next_at.is_none());
    local.close().await;
    crate::local_runtime::test_support::remove_test_root(&root).await;
}
