//! Perplexity Search probes verify real search results on POST /search without chat or fetch confusion.
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Request, StatusCode},
    routing::post,
    Json, Router,
};
use neuro_gateway::{db, http::router::build_router, local_runtime::LocalRuntime};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
#[path = "../../console_contract_support/mod.rs"]
mod support;
use support::*;

type Calls = Arc<Mutex<Vec<String>>>;

async fn search(
    State(calls): State<Calls>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, String) {
    assert!(matches!(
        body["query"].as_str(),
        Some("Rust documentation" | "Rust programming language official documentation")
    ));
    assert_eq!(body, json!({"query": body["query"], "max_results": 3}));
    assert!(headers.get("x-api-key").is_none());
    let key = headers["authorization"]
        .to_str()
        .unwrap()
        .strip_prefix("Bearer ")
        .unwrap()
        .to_string();
    calls.lock().unwrap().push(key.clone());
    match key.as_str() {
        "good-secret" => (
            StatusCode::OK,
            json!({
                "id": "req-1",
                "results": [{
                    "title": "Rust Programming Language",
                    "url": "https://www.rust-lang.org/",
                    "snippet": "Empowering everyone to build reliable software."
                }]
            })
            .to_string(),
        ),
        "bad-secret" => (StatusCode::UNAUTHORIZED, "do not expose bad-secret".into()),
        "payment-secret" => (StatusCode::PAYMENT_REQUIRED, "payment-secret".into()),
        "forbidden-secret" => (StatusCode::FORBIDDEN, "forbidden-secret".into()),
        "limited-secret" => (StatusCode::TOO_MANY_REQUESTS, "limited-secret".into()),
        "empty-secret" => (StatusCode::OK, json!({"id": "req-2", "results": []}).to_string()),
        "invalid-secret" => (StatusCode::OK, "not JSON invalid-secret".into()),
        "huge-secret" => (StatusCode::OK, "x".repeat(1_048_577)),
        "error-secret" => (
            StatusCode::OK,
            json!({"error": "error-secret", "results": [{"url": "https://example.com", "title": "Example"}]}).to_string(),
        ),
        "malformed-secret" => (
            StatusCode::OK,
            json!({"results": [{"url": "javascript:alert(1)", "title": "Invalid"}]}).to_string(),
        ),
        _ => panic!("unexpected credential"),
    }
}

async fn send(state: &Arc<neuro_gateway::state::AppState>, grant: &str, body: Value) -> Value {
    let path = if body.is_null() {
        "/v1/internal/gateway/console/credentials/good/probe"
    } else {
        "/v1/internal/gateway/console/providers/perplexity-search-api/probe"
    };
    let response = build_router(state.clone())
        .oneshot(
            Request::post(path)
                .header("x-management-token", MANAGEMENT_TOKEN)
                .header("x-secret-grant", grant)
                .header("content-type", "application/json")
                .body(Body::from(if body.is_null() {
                    String::new()
                } else {
                    body.to_string()
                }))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    parse_json(response).await
}

#[tokio::test]
async fn perplexity_search_probes_use_official_search_wire_and_reject_fetch_models() {
    let calls = Calls::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = Router::new()
        .route("/search", post(search))
        .with_state(calls.clone());
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let ids = [
        "good",
        "bad",
        "payment",
        "forbidden",
        "limited",
        "empty",
        "invalid",
        "huge",
        "error",
        "malformed",
        "disabled",
    ];
    let credentials = ids.map(|id| {
        json!({
            "id": id,
            "api_key": format!("{id}-secret"),
            "enabled": id != "disabled",
            "supported_models": ["perplexity-search"]
        })
    });
    let mut fixture = ConsoleStateFixture::new(
        serde_json::from_value(json!({
            "providers": [{
                "id": "perplexity-search-api",
                "preset": "perplexity-search",
                "base_url": format!("http://{address}"),
                "call_flow": {"call_adapter": "auto", "fingerprint_adapter": "auto", "special_adapter": "auto"},
                "supported_models": ["perplexity-search", "search"],
                "credentials": credentials
            }],
            "model_routes": [],
            "aliases": {}
        }))
        .unwrap(),
        false,
    );
    let directory = std::env::temp_dir().join(format!(
        "perplexity-search-contract-{}",
        uuid::Uuid::new_v4()
    ));
    let local = LocalRuntime::open(&directory).await.unwrap();
    Arc::get_mut(&mut fixture.state).unwrap().local_runtime = Some(local.clone());
    let grant = grant_console_secret_access(&fixture.state).await;

    for (id, status, message) in [
        ("good", "passed", "Search returned 1 web result"),
        ("bad", "failed", "HTTP 401"),
        ("payment", "failed", "HTTP 402"),
        ("forbidden", "failed", "HTTP 403"),
        ("limited", "failed", "HTTP 429"),
        ("empty", "failed", "no usable web results"),
        ("invalid", "failed", "invalid JSON"),
        ("huge", "failed", "exceeded 1 MiB"),
        ("error", "failed", "no usable web results"),
        ("malformed", "failed", "no usable web results"),
        ("disabled", "unsupported", "disabled"),
    ] {
        let body = send(
            &fixture.state,
            &grant,
            json!({"prompt": "Rust documentation", "model": "perplexity-search", "credentialIds": [id]}),
        )
        .await;
        let result = &body["result"]["results"][0];
        assert_eq!(result["status"], status, "{body}");
        assert!(
            result["message"].as_str().unwrap().contains(message),
            "{body}"
        );
        assert!(!body.to_string().contains("-secret"));
    }

    for unsupported_model in ["sonar", "perplexity-fetch", "fetch"] {
        let unsupported = send(
            &fixture.state,
            &grant,
            json!({"prompt": "Rust documentation", "model": unsupported_model, "credentialIds": ["good"]}),
        )
        .await;
        assert_eq!(
            unsupported["result"]["unsupportedCount"], 1,
            "{unsupported}"
        );
    }

    let default_probe = send(&fixture.state, &grant, Value::Null).await;
    assert_eq!(
        default_probe["result"]["status"], "passed",
        "{default_probe}"
    );
    assert_eq!(calls.lock().unwrap().len(), 11);

    let audits = local
        .list_audits(&db::RequestAuditFilters::default())
        .await
        .unwrap();
    assert_eq!(audits.len(), 11);
    assert!(audits
        .iter()
        .all(|a| a.protocol_family == "search" && a.endpoint_kind == "search"));

    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    drop(fixture);
    local.close().await;
    drop(local);
    for attempt in 0..40 {
        match std::fs::remove_dir_all(&directory) {
            Ok(()) => break,
            Err(error)
                if cfg!(windows)
                    && matches!(error.raw_os_error(), Some(32 | 33))
                    && attempt < 39 =>
            {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
            Err(error) => panic!("cannot clean isolated search fixture: {error}"),
        }
    }
}
