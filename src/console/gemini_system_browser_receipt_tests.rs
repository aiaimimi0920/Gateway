//! Poll real management routes for a login admitted before capture failed.
use super::{waiting_session, GeminiAuthSessionStatus};
use crate::console::{gemini_auth_session_manager, ConsoleRequestContext};
use crate::http::router::build_router;
use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

#[path = "../../tests/console_contract_support/mod.rs"]
mod support;
use support::*;
const ENDPOINT: &str = "/v1/internal/gateway/console/gemini-auth-sessions";

fn fixture() -> ConsoleStateFixture {
    ConsoleStateFixture::new(document("selected-pool", "fixture", "fixture"), true)
}

fn failed_receipt(owner: &str, grant: &str) -> String {
    let manager = gemini_auth_session_manager();
    let mut session = waiting_session();
    session.id = uuid::Uuid::new_v4().to_string();
    manager.register_system_browser_session(&session, owner, grant);
    manager.finish_system_browser_session(&session.id, Err("synthetic capture failure".into()));
    assert_eq!(
        manager.get_session(&session.id).unwrap().status,
        GeminiAuthSessionStatus::Failed
    );
    session.id
}

#[tokio::test]
async fn system_browser_receipt_requires_its_original_grant_and_owner_and_disallows_completion() {
    let f = fixture();
    let grant = grant_console_secret_access(&f.state).await;
    let other_grant = grant_console_secret_access(&f.state).await;
    let actor = f
        .state
        .console_auth
        .authenticate_management_token(&ConsoleRequestContext::loopback(), MANAGEMENT_TOKEN)
        .unwrap();
    for (owner, expected) in [
        (actor.token_fingerprint(), StatusCode::OK),
        ("other-owner", StatusCode::NOT_FOUND),
    ] {
        let endpoint = format!("{ENDPOINT}/{}", failed_receipt(owner, &grant));
        for invalid in [None, Some("expired-or-invalid")] {
            let response =
                send_console_json(&f.state, Method::GET, &endpoint, Value::Null, invalid, None)
                    .await;
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            assert!(parse_json(response).await.get("session").is_none());
        }
        let response = send_console_json(
            &f.state,
            Method::GET,
            &endpoint,
            Value::Null,
            Some(&other_grant),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        for (access, capability, status) in [
            (other_grant.as_str(), grant.as_str(), expected),
            ("expired-or-invalid", grant.as_str(), StatusCode::FORBIDDEN),
            (other_grant.as_str(), "wrong-owner", StatusCode::NOT_FOUND),
            (other_grant.as_str(), "", StatusCode::NOT_FOUND),
        ] {
            let response = build_router(Arc::clone(&f.state))
                .oneshot(
                    Request::get(&endpoint)
                        .header("x-management-token", MANAGEMENT_TOKEN)
                        .header("x-secret-grant", access)
                        .header("x-gemini-auth-owner", capability)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            if status == StatusCode::OK {
                assert_eq!(response.headers()["cache-control"], "no-store");
            } else {
                assert!(parse_json(response).await.get("session").is_none());
            }
        }
        let response = send_console_json(
            &f.state,
            Method::GET,
            &endpoint,
            Value::Null,
            Some(&grant),
            None,
        )
        .await;
        assert_eq!(response.status(), expected);
        if expected == StatusCode::OK {
            assert_eq!(response.headers()["cache-control"], "no-store");
        }
        let response = send_console_json(
            &f.state,
            Method::POST,
            &format!("{endpoint}/complete"),
            json!({}),
            None,
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(parse_json(response).await.get("session").is_none());
    }
}

#[tokio::test]
async fn system_browser_poll_preserves_grant_origin_without_treating_host_as_origin() {
    let f = fixture();
    let router = build_router(Arc::clone(&f.state));
    let origin = "http://127.0.0.1:4200";
    let host = "127.0.0.1:4200";
    let response = router
        .clone()
        .oneshot(
            Request::post("/v1/internal/gateway/console/session/confirm-secret-access")
                .header("host", host)
                .header("origin", origin)
                .header("x-management-token", MANAGEMENT_TOKEN)
                .header("content-type", "application/json")
                .body(Body::from(json!({"token": MANAGEMENT_TOKEN}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = parse_json(response).await;
    let grant = body["grant"].as_str().unwrap();
    let actor = f
        .state
        .console_auth
        .authenticate_management_token(&ConsoleRequestContext::loopback(), MANAGEMENT_TOKEN)
        .unwrap();
    let id = failed_receipt(actor.token_fingerprint(), grant);
    let endpoint = format!("{ENDPOINT}/{id}");
    for (method, sent_origin, owner, expected) in [
        (Method::GET, None, grant, StatusCode::FORBIDDEN),
        (Method::GET, Some(origin), grant, StatusCode::OK),
        (Method::POST, Some(origin), grant, StatusCode::OK),
        (
            Method::POST,
            Some("http://127.0.0.1:4201"),
            grant,
            StatusCode::FORBIDDEN,
        ),
        (
            Method::POST,
            Some(origin),
            "wrong-owner",
            StatusCode::NOT_FOUND,
        ),
    ] {
        let mut request = Request::builder()
            .uri(&endpoint)
            .method(method)
            .header("host", host)
            .header("x-management-token", MANAGEMENT_TOKEN)
            .header("x-secret-grant", grant)
            .header("x-gemini-auth-owner", owner);
        if let Some(value) = sent_origin {
            request = request.header("origin", value);
        }
        let response = router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        if expected == StatusCode::OK {
            assert_eq!(response.headers()["cache-control"], "no-store");
            assert_eq!(parse_json(response).await["session"]["id"], id);
        } else {
            let error = parse_json(response).await;
            assert!(error.get("session").is_none());
            if expected == StatusCode::FORBIDDEN {
                assert_eq!(error["error"]["code"], "console_secret_access_required");
            }
        }
    }
}
