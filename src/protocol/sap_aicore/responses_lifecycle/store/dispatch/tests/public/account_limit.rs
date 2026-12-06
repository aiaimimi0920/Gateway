//! A paused durable create owns the same exact-account permit as ordinary inference.
use super::*;

#[tokio::test]
async fn sap_aicore_stored_create_holds_exact_account_permit_until_finished() {
    Box::pin(async {
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let wire = Arc::new(Wire {
            pause_create: Some((started.clone(), release.clone())),
            ..Wire::default()
        });
        let (origin, fixture, server) = prepare(wire).await;
        let routes = &fixture.state.route_config;
        let mut doc = routes.snapshot().document().clone();
        doc.providers[0]
            .credentials
            .iter_mut()
            .find(|credential| credential.id.as_deref() == Some("exact"))
            .unwrap()
            .max_concurrent_requests = Some(1);
        let candidate = routes
            .replace_document(doc)
            .unwrap()
            .resolve_candidates_with_constraint(Some(MODEL), None)
            .candidates
            .into_iter()
            .find(|candidate| candidate.payload.credential_id.as_deref() == Some("exact"))
            .unwrap();
        assert_eq!(candidate.max_concurrent_requests, Some(1));
        test_support::origin(origin, async {
            let first = fixture.open("responses", create());
            tokio::pin!(first);
            tokio::select! {
                _ = started.notified() => {},
                response = &mut first => panic!("premature response: {}", response.status()),
            }

            let other = fixture
                .state
                .lifecycle
                .account_concurrency
                .acquire(&fixture.state, &candidate);
            tokio::pin!(other);
            // Local admission is immediately ready without an occupied slot.
            assert!(futures::poll!(&mut other).is_pending());
            release.notify_one();
            let (status, body) = read(first.await).await;
            assert_eq!(status, StatusCode::OK, "{body}");
            let permit = tokio::time::timeout(std::time::Duration::from_secs(3), other)
                .await
                .expect("account permit not released")
                .unwrap();
            assert!(permit.is_some());
        })
        .await;
        fixture.finish().await;
        server.abort();
        let _ = server.await;
    })
    .await;
}
