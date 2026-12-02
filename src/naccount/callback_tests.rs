use super::*;
use axum::{
    routing::{get, post},
    Json, Router,
};
use tokio::net::TcpListener;
#[path = "../../tests/console_contract_support/mod.rs"]
mod support;

#[tokio::test]
async fn invalid_then_valid_callback_on_same_listener_finishes_exchange() {
    let fixture = support::ConsoleStateFixture::new(
        serde_json::from_value(json!({"providers":[]})).unwrap(),
        false,
    );
    let runtime = Arc::new(NAccountRuntime::default());
    let issuer = TcpListener::bind("127.0.0.1:0").await.unwrap();
    runtime.set_test_issuer(format!("http://{}", issuer.local_addr().unwrap()));
    let server = tokio::spawn(async move {
        let routes = Router::new()
            .route(
                "/oauth2/v1/token",
                post(|| async { Json(json!({"access_token":"fixture"})) }),
            )
            .route(
                "/oauth2/v1/userinfo",
                get(|| async { Json(json!({"sub":"fixture-user"})) }),
            );
        axum::serve(issuer, routes).await.unwrap();
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/v1/naccount/callback?code=fixture&state=",
        listener.local_addr().unwrap()
    );
    {
        let mut inner = runtime.inner.lock().await;
        inner.hydrated = true;
        inner.current = Some(NAccountRecord {
            state: "right".into(),
            started_at: now_secs(),
            ..Default::default()
        });
        inner.fallback_listener = Some(tokio::spawn(serve_fallback_callback(
            listener,
            runtime.clone(),
            fixture.state.clone(),
        )));
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    for (state, expected) in [("wrong", 400), ("right", 200)] {
        assert_eq!(
            client
                .get(format!("{url}{state}"))
                .send()
                .await
                .unwrap()
                .status()
                .as_u16(),
            expected
        );
    }
    assert_eq!(
        runtime
            .inner
            .lock()
            .await
            .current
            .as_ref()
            .unwrap()
            .principal,
        "fixture-user"
    );
    server.abort();
}
