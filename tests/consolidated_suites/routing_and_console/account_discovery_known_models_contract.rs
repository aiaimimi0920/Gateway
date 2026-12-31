//! Known model candidates bypass unavailable catalogues without bypassing secret access.
use axum::{
    http::{HeaderMap, Method, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use neuro_gateway::routing::config::RouteConfigYaml;
use serde_json::{json, Value};
#[path = "../../console_contract_support/mod.rs"]
mod support;
use support::*;

#[tokio::test]
async fn known_models_work_through_management_without_catalogue_or_key_disclosure() {
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["x-api-key"], "synthetic-private-key");
            assert!(!headers.contains_key("authorization"));
            assert_eq!(headers["x-fixture-account"], "account-probe");
            if body.to_string().contains("Reply with only OK.") {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error":{"code":"request_too_small"}})),
                )
                    .into_response();
            }
            assert!(body.to_string().contains("test matrix"));
            Json(json!({"choices":[{"message":{"content":"OK"}}]})).into_response()
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let root = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    let document: RouteConfigYaml = serde_json::from_value(json!({"providers":[{
        "id":"pool", "adapter":"openai_compatible", "base_url":root,
        "auth_mode":"x-api-key", "headers":{"x-fixture-account":"account-probe"},
        "call_flow":{"call_adapter":"openai","fingerprint_adapter":"auto","special_adapter":"none"},
        "supported_models":["provider-model"],
        "credentials":[{"id":"account", "api_key":"synthetic-private-key",
            "supported_models":["account-model"]}]}],"model_routes":[]}))
    .unwrap();
    let fixture = ConsoleStateFixture::new(document, true);
    let endpoint = "/v1/internal/gateway/console/account-discovery";
    let denied = send_console_json(
        &fixture.state,
        Method::POST,
        endpoint,
        json!({"credentialId":"account","models":["draft-model"]}),
        None,
        None,
    )
    .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let grant = grant_console_secret_access(&fixture.state).await;
    let revision = fixture
        .state
        .route_config
        .snapshot()
        .revision()
        .id()
        .to_string();
    for (request, expected) in [
        (json!({"credentialId":"account"}), "account-model"),
        (
            json!({"credentialId":"account","models":["draft-model"]}),
            "draft-model",
        ),
    ] {
        let response = send_console_json(
            &fixture.state,
            Method::POST,
            endpoint,
            request,
            Some(&grant),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let body = parse_json(response).await;
        assert_eq!(body["discovery"]["verified_models"], json!([expected]));
        assert!(body["discovery"]["probes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["attempts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["status"] == "request_too_small")));
        assert!(!body.to_string().contains("synthetic-private-key"));
    }
    for request in [
        json!({"credentialId":"account","models":[""]}),
        json!({"credentialId":"account","models":["draft-model"],"baseUrl":root}),
    ] {
        let response = send_console_json(
            &fixture.state,
            Method::POST,
            endpoint,
            request,
            Some(&grant),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    assert_eq!(
        fixture.state.route_config.snapshot().revision().id(),
        revision
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn saved_account_normal_responses_probe_requires_completed_stream() {
    let upstream = Router::new().route(
        "/v1/responses",
        post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["x-api-key"], "synthetic-private-key");
            assert_eq!(headers["x-fixture-account"], "account-probe");
            assert!(!headers.contains_key("authorization"));
            if body.to_string().contains("Reply with only OK.") {
                return (StatusCode::BAD_REQUEST, Json(json!({"error":{"code":"request_too_small"}}))).into_response();
            }
            assert!(body.to_string().contains("test matrix"));
            if body["stream"] != true {
                return (StatusCode::BAD_REQUEST, Json(json!({"error":{"code":"stream_required"}}))).into_response();
            }
            assert_eq!(headers["accept"], "text/event-stream");
            assert_eq!(body["parallel_tool_calls"], true);
            let stream = if body["model"] == "complete-model" {
                concat!("data: {\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}\n\n",
                    "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n")
            } else {
                "data: {\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}\n\n"
            };
            ([("content-type", "text/event-stream")], stream).into_response()
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let root = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    let document: RouteConfigYaml = serde_json::from_value(json!({"providers":[{
        "id":"pool", "adapter":"openai_compatible", "base_url":root,
        "auth_mode":"x-api-key", "headers":{"x-fixture-account":"account-probe"},
        "call_flow":{"call_adapter":"openai","fingerprint_adapter":"auto","special_adapter":"none"},
        "supported_models":["complete-model", "truncated-model"],
        "credentials":[{"id":"account", "api_key":"synthetic-private-key"}]}],"model_routes":[]}))
    .unwrap();
    let fixture = ConsoleStateFixture::new(document, true);
    let grant = grant_console_secret_access(&fixture.state).await;
    let endpoint = "/v1/internal/gateway/console/account-discovery";
    let result = send_console_json(
        &fixture.state,
        Method::POST,
        endpoint,
        json!({"credentialId":"account", "models":["complete-model"]}),
        Some(&grant),
        None,
    )
    .await;
    assert_eq!(result.status(), StatusCode::OK);
    let result = parse_json(result).await;
    let probes = result["discovery"]["probes"].as_array().unwrap();
    let probe = probes
        .iter()
        .find(|probe| probe["protocol"] == "responses")
        .unwrap();
    let attempts = probe["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 3);
    assert_eq!(attempts[0]["status"], "request_too_small");
    assert_eq!(attempts[2]["status"], "supported");
    assert_eq!(attempts[2]["streaming"], true);
    let result = send_console_json(
        &fixture.state,
        Method::POST,
        endpoint,
        json!({"credentialId":"account", "models":["truncated-model"]}),
        Some(&grant),
        None,
    )
    .await;
    assert!(!result.status().is_success());
    server.abort();
    let _ = server.await;
}
