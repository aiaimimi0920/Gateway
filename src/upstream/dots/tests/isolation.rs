use super::{fixture::Server, *};
use crate::upstream::request_identity_context::{self as identity, Context};

async fn scoped(
    scope: &str,
    runtime: &Runtime,
    server: &Server,
    account: &str,
    payload: &ProviderAccountPayload,
    request: &CanonicalRelayRequest,
    model: &str,
) -> Result<Value, GatewayError> {
    identity::within(
        Context {
            caller_scope: scope.into(),
            ..Default::default()
        },
        async {
            runtime
                .execute_json_at(
                    &rquest::Client::builder().no_proxy().build().unwrap(),
                    Duration::from_secs(3),
                    account,
                    payload,
                    request,
                    model,
                    &server.url,
                )
                .await
        },
    )
    .await
}

#[tokio::test]
async fn dots_previous_requires_caller_provider_credential_token_account_model_and_config() {
    let server = Server::start(vec![vec![delta("first"), done()], vec![done()]], false).await;
    let runtime = Runtime::default();
    let mut credentials = payload();
    credentials.credential_id = Some("credential-a".into());
    let first = scoped(
        "caller-a",
        &runtime,
        &server,
        "account-a",
        &credentials,
        &request(false),
        "fixture-model",
    )
    .await
    .unwrap();
    let continuation = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","input":"next","previous_response_id":first["id"]
    }))
    .unwrap();
    let pin = runtime
        .continuation_pin(&continuation, "caller-a")
        .unwrap()
        .unwrap();
    assert_eq!(pin.credential_id.as_deref(), Some("credential-a"));
    assert!(runtime.continuation_pin(&continuation, "caller-b").is_err());
    for (caller, account, model) in [
        ("caller-b", "account-a", "fixture-model"),
        ("caller-a", "account-b", "fixture-model"),
        ("caller-a", "account-a", "other-model"),
    ] {
        assert!(scoped(
            caller,
            &runtime,
            &server,
            account,
            &credentials,
            &continuation,
            model
        )
        .await
        .is_err());
    }
    for field in ["credential", "token", "account"] {
        let mut changed = credentials.clone();
        match field {
            "credential" => changed.credential_id = Some("credential-b".into()),
            "token" => changed.api_key = "other-token".into(),
            _ => {
                changed
                    .headers
                    .insert("ChatGPT-Account-Id".into(), "other-account".into());
            }
        }
        assert!(scoped(
            "caller-a",
            &runtime,
            &server,
            "account-a",
            &changed,
            &continuation,
            "fixture-model"
        )
        .await
        .is_err());
    }
    let mut controls = continuation.clone();
    controls.raw_body["reasoning"] = json!({"effort":"high"});
    assert!(scoped(
        "caller-a",
        &runtime,
        &server,
        "account-a",
        &credentials,
        &controls,
        "fixture-model"
    )
    .await
    .is_err());
    assert_eq!(server.seen().len(), 3);
    assert!(scoped(
        "caller-a",
        &runtime,
        &server,
        "account-a",
        &credentials,
        &continuation,
        "fixture-model"
    )
    .await
    .is_ok());
}

#[tokio::test]
async fn dots_pending_tool_calls_are_caller_bound_and_keep_the_same_route_pin() {
    let server = Server::start(vec![vec![tool("c")], vec![done()]], false).await;
    let runtime = Runtime::default();
    let first = scoped(
        "caller-a",
        &runtime,
        &server,
        "account-a",
        &payload(),
        &request(true),
        "fixture-model",
    )
    .await
    .unwrap();
    let mut body = request(true).raw_body;
    body["input"] = json!([{"type":"function_call_output",
        "call_id":first["output"][0]["call_id"],"output":"result"}]);
    let continuation = crate::protocol::responses::normalize_responses(body).unwrap();
    assert!(runtime.continuation_pin(&continuation, "caller-b").is_err());
    assert_eq!(
        runtime
            .continuation_pin(&continuation, "caller-a")
            .unwrap()
            .unwrap()
            .provider_account_id,
        "account-a"
    );
    assert!(scoped(
        "caller-b",
        &runtime,
        &server,
        "account-a",
        &payload(),
        &continuation,
        "fixture-model"
    )
    .await
    .is_err());
    assert_eq!(server.seen().len(), 3);
    scoped(
        "caller-a",
        &runtime,
        &server,
        "account-a",
        &payload(),
        &continuation,
        "fixture-model",
    )
    .await
    .unwrap();
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Attach",
            "RespondServerRequest"
        ]
    );
}

#[tokio::test]
async fn dots_without_authenticated_scope_is_stateless_and_cannot_advertise_tools_or_resume() {
    let server = Server::start(
        vec![vec![delta("first"), done()], vec![delta("second"), done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let first = scoped(
        "",
        &runtime,
        &server,
        "account-a",
        &payload(),
        &request(false),
        "fixture-model",
    )
    .await
    .unwrap();
    assert!(runtime.pending.lock().unwrap().is_empty());
    assert_eq!(
        runtime.slots.available_permits(),
        super::super::state::CAPACITY
    );
    let full = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","input":[
            {"role":"user","content":"hello"},{"role":"assistant","content":"first"},
            {"role":"user","content":"next"}
        ]
    }))
    .unwrap();
    scoped(
        "",
        &runtime,
        &server,
        "account-a",
        &payload(),
        &full,
        "fixture-model",
    )
    .await
    .unwrap();
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Prewarm",
            "Attach",
            "AddUserMessage"
        ]
    );
    assert!(runtime.pending.lock().unwrap().is_empty());
    let previous = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","input":"next","previous_response_id":first["id"]
    }))
    .unwrap();
    assert!(runtime.continuation_pin(&previous, "").is_err());
    let output = crate::protocol::responses::normalize_responses(json!({
        "model":"fixture-model","input":[
            {"type":"function_call_output","call_id":"call_dots_unknown","output":"result"}
        ]
    }))
    .unwrap();
    for request in [request(true), previous, output] {
        let error = scoped(
            "",
            &runtime,
            &server,
            "account-a",
            &payload(),
            &request,
            "fixture-model",
        )
        .await
        .unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_caller_scope_required"));
        assert_eq!(error.http_status, Some(401));
    }
    assert_eq!(server.seen().len(), 6);
}
