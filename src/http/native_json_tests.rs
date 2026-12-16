//! The raw extractor retains the public JSON boundary and cannot bypass body limits.
use super::*;
use axum::{
    body::Body,
    extract::DefaultBodyLimit,
    http::{Request as HttpRequest, StatusCode},
    routing::post,
    Router,
};
use tower::ServiceExt;

fn app() -> Router {
    Router::new()
        .route(
            "/",
            post(|body: NativeJson| async move {
                assert_eq!(body.wire.body.as_ref(), b"{ \"tools\": [] }\n");
                assert_eq!(body.value, serde_json::json!({"tools":[]}));
                StatusCode::OK
            }),
        )
        .layer(DefaultBodyLimit::max(64))
}

#[tokio::test]
async fn native_json_preserves_bytes_and_accepts_standard_json_media_types() {
    for media in [
        "application/json",
        "APPLICATION/JSON; charset=utf-8",
        "application/vendor+json",
    ] {
        let response = app()
            .oneshot(
                HttpRequest::post("/")
                    .header("content-type", media)
                    .body(Body::from("{ \"tools\": [] }\n"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}

#[tokio::test]
async fn native_json_rejects_ambiguous_invalid_oversized_or_untyped_requests() {
    for (body, mime, status) in [
        (
            "{\"model\":\"a\",\"model\":\"b\"}".to_owned(),
            "application/json",
            StatusCode::BAD_REQUEST,
        ),
        (
            "not JSON".to_owned(),
            "application/json",
            StatusCode::BAD_REQUEST,
        ),
        (
            "x".repeat(65),
            "application/json",
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        ("{}".to_owned(), "text/plain", StatusCode::BAD_REQUEST),
    ] {
        let response = app()
            .oneshot(
                HttpRequest::post("/")
                    .header("content-type", mime)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), status);
    }
}

#[tokio::test]
async fn native_json_preserves_outer_streaming_limit_status() {
    let body = Body::from_stream(futures::stream::iter([
        Ok::<_, std::io::Error>(Bytes::from_static(b"                ")),
        Ok(Bytes::from_static(b"{}")),
    ]));
    let response = app()
        .layer(tower_http::limit::RequestBodyLimitLayer::new(16))
        .oneshot(
            HttpRequest::post("/")
                .header("content-type", "application/json")
                .body(body)
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let body = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .unwrap();
    let error: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(error["error"]["code"], "request_too_large");
}

#[tokio::test]
async fn native_json_retains_optional_codex_metadata_header_order() {
    let request = HttpRequest::post("/")
        .header("Session_Id", "codex-cli-underscore")
        .header("x-openai-subagent", "collab_spawn")
        .header("SESSION-ID", "codex-cli-underscore")
        .header("x-openai-internal-codex-residency", "us")
        .header("x-codex-parent-thread-id", "fixture-parent")
        .header("x-codex-routing-hint", "fixture-route")
        .header("x-openai-memgen-request", "true")
        .header("content-type", "application/json")
        .header("cookie", "must-not-forward")
        .header("x-internal-api-key", "must-not-forward")
        .header("x-request-id", "generated-locally")
        .extension(ClientRequestId(false))
        .body(Body::from("{}"))
        .unwrap();
    let native = NativeJson::from_request(request, &()).await.unwrap();
    assert!(!native.wire.client_request_id);
    assert_eq!(
        native.wire.header_order,
        [
            "session-id",
            "x-openai-subagent",
            "x-openai-internal-codex-residency",
            "x-codex-parent-thread-id",
            "x-codex-routing-hint",
            "x-openai-memgen-request",
            "content-type"
        ]
    );
}

#[test]
fn native_header_order_retains_only_the_first_session_slot_and_client_trace() {
    let request = HttpRequest::get("/")
        .header("Thread-Id", "a")
        .header("Session-Id", "s")
        .header("Sec-WebSocket-Key", "handshake-only")
        .header("ChatGPT-Account-Id", "not-authoritative")
        .header("X-Request-Id", "client")
        .header("Session_Id", "s")
        .header("Authorization", "fixture")
        .body(())
        .unwrap();
    assert_eq!(
        native_header_order(request.headers(), true),
        ["thread-id", "session-id", "x-request-id", "authorization"]
    );
}
