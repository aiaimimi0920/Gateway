//! Test-only, in-memory first-turn evidence. Never emit headers, values, input text or IDs.
use axum::{
    body::{to_bytes, Body},
    extract::Request,
    middleware::Next,
    response::Response,
};
use serde_json::Value;

pub(super) async fn observe(req: Request, next: Next) -> Response {
    if req.method() != "POST" || req.uri().path() != super::RESP {
        return next.run(req).await;
    }
    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, 1024 * 1024)
        .await
        .expect("bounded local test request");
    {
        let wire: Value = serde_json::from_slice(&bytes).expect("expected Responses JSON");
        let input = wire["input"].as_array().expect("expected structured input");
        let tools = wire["tools"].as_array().map_or(0, Vec::len);
        let instructions = wire["instructions"].as_str().is_some_and(|s| !s.is_empty());
        let predecessor = !wire["previous_response_id"].is_null();
        let conversation = !wire["conversation"].is_null();
        let session = !wire["session_id"].is_null();
        let explicit_user = !wire["user"].is_null();
        let store = wire["store"] == true;
        let users = input.iter().filter(|m| m["role"] == "user").count();
        let developer = input.iter().filter(|m| m["role"] == "developer").count();
        let requires_choice = !wire["tool_choice"].is_null()
            && !matches!(wire["tool_choice"].as_str(), Some("auto" | "none"));
        eprintln!("Codex first turn: items={} user={users} developer={developer} instructions={instructions} tools={tools} required_choice={requires_choice} predecessor={predecessor} conversation={conversation} session={session} explicit_user={explicit_user} store={store}", input.len());
        assert!(wire["stream"] == true && tools > 0 && users > 0);
        assert!(!predecessor && !conversation && !session && !explicit_user && !store);
    }
    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}

pub(super) async fn check_audits(state: &neuro_gateway::state::AppState) {
    use std::time::Duration;
    let local = state.local_runtime.as_ref().unwrap();
    let rows = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let rows = local.list_audits(&Default::default()).await.unwrap();
            if rows.len() >= 2 && rows.iter().all(|r| r.completed_at.is_some()) {
                break rows;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("two completed fixture audits");
    assert_eq!(rows.len(), 2);
    for (model, sent) in [(super::AUTO, false), (super::FIXTURE, true)] {
        let row = rows
            .iter()
            .find(|r| r.requested_model.as_deref() == Some(model))
            .unwrap();
        let trace = row.route_trace.as_ref().unwrap();
        assert_eq!(row.endpoint_kind, "responses");
        assert!(row.stream);
        assert_eq!(trace["routeAttemptCount"], u32::from(sent));
        if sent {
            assert_eq!(row.provider_account_id.as_deref(), Some("canary"));
            assert_eq!(row.upstream_status, Some(200));
        } else {
            assert!(row.provider_account_id.is_none());
            assert_eq!(trace["errorCode"], "cursor_local_unsupported");
        }
    }
}
