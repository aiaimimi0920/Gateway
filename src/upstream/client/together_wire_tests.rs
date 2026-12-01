//! Together preset guards and its shared OpenAI transport contract (synthetic loopback only).
use super::*;
use axum::{
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};

const CHAT_MODEL: &str = "meta-llama/Llama-3.3-70B-Instruct-Turbo";
const KEY: &str = "together-synthetic-contract";

async fn chat_reply(headers: HeaderMap, Json(body): Json<Value>) -> axum::response::Response {
    assert_eq!(headers["authorization"], format!("Bearer {KEY}").as_str());
    assert!(!headers.contains_key("cookie"));
    assert_eq!(body["model"], CHAT_MODEL);
    assert!(!body.to_string().contains(KEY));
    if body["messages"][0]["content"] == "deny" {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":{"message":"invalid api key"}})),
        )
            .into_response();
    }
    if body["stream"] == true {
        return (
            [("content-type", "text/event-stream")],
            "data: {\"choices\":[{\"delta\":{\"content\":\"OK\"}}]}\n\ndata: [DONE]\n\n",
        )
            .into_response();
    }
    if body["messages"].as_array().unwrap().len() > 1 {
        assert_eq!(body["messages"][1]["tool_calls"][0]["id"], "call_1");
        assert_eq!(body["messages"][2]["tool_call_id"], "call_1");
        return Json(json!({
            "model": CHAT_MODEL,
            "choices": [{"message": {"role": "assistant", "content": "done"}, "finish_reason": "stop"}]
        }))
        .into_response();
    }
    // Namespaced Together models must preserve native OpenAI tools without XML injection.
    assert_eq!(body["tools"][0]["function"]["name"], "lookup");
    Json(json!({
        "model": CHAT_MODEL,
        "choices": [{
            "message": {
                "role": "assistant",
                "tool_calls": [{"id": "call_1", "type": "function", "function": {"name": "lookup", "arguments": "{}"}}]
            },
            "finish_reason": "tool_calls"
        }]
    }))
    .into_response()
}

#[tokio::test]
async fn together_chat_native_tools_sse_and_origin_validation() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let app = Router::new().route("/v1/chat/completions", post(chat_reply));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let preset = crate::preset::get_builtin_preset("together-openai").unwrap();
    assert_eq!(preset.auth_mode.as_deref(), Some("bearer"));
    assert!(preset.default_model.is_none() && preset.responses_path.is_none());

    let overrides = serde_json::from_value(
        json!({"base_url": crate::protocol::together::BASE, "api_key": KEY}),
    )
    .unwrap();
    let mut account = crate::preset::compile_provider_account(&preset, &overrides);
    crate::protocol::together::validate(Some("together-openai"), &account).unwrap();

    account.base_url = crate::protocol::together::ALT_BASE.into();
    crate::protocol::together::validate(Some("together-openai"), &account).unwrap();

    account.base_url = base;
    assert!(crate::protocol::together::validate(Some("together-openai"), &account).is_err());
    // This local payload exercises the shared adapter only. Official-preset origin
    // rejection is tested through RouteConfigStore below, before any transport runs.
    account.call_flow = Some(
        serde_json::from_value(
            json!({"call_adapter":"auto","fingerprint_adapter":"auto","special_adapter":"auto"}),
        )
        .unwrap(),
    );

    let mut client = UpstreamClient::new(3);
    client.http = rquest::Client::builder().no_proxy().build().unwrap();
    let user = json!({"role":"user","content":"lookup"});
    let req = openai::normalize_chat_completions(json!({
        "model": CHAT_MODEL,
        "messages": [user],
        "tools": [{"type":"function","function":{"name":"lookup","parameters":{"type":"object","properties":{}}}}]
    }))
    .unwrap();
    let answer = client
        .execute(&account, &req, CHAT_MODEL, None)
        .await
        .unwrap();
    let tool = &answer.tool_calls[0];
    assert_eq!(tool.name.as_deref(), Some("lookup"));

    let req = openai::normalize_chat_completions(json!({
        "model": CHAT_MODEL,
        "messages": [
            user,
            {"role":"assistant","tool_calls":[{"id":tool.id,"type":"function","function":{"name":tool.name,"arguments":tool.arguments}}]},
            {"role":"tool","tool_call_id":tool.id,"content":"42"}
        ]
    }))
    .unwrap();
    assert_eq!(
        client
            .execute(&account, &req, CHAT_MODEL, None)
            .await
            .unwrap()
            .text,
        "done"
    );

    let req = openai::normalize_chat_completions(
        json!({"model":CHAT_MODEL,"messages":[user],"stream":true}),
    )
    .unwrap();
    let UpstreamStreamingResponse::Http(resp) = client
        .execute_stream(&account, &req, CHAT_MODEL, None)
        .await
        .unwrap()
    else {
        panic!("expected SSE");
    };
    let sse = resp.text().await.unwrap();
    assert!(sse.contains("\"content\":\"OK\"") && sse.contains("data: [DONE]"));

    let deny_req = openai::normalize_chat_completions(
        json!({"model":CHAT_MODEL,"messages":[{"role":"user","content":"deny"}]}),
    )
    .unwrap();
    let err = client
        .execute(&account, &deny_req, CHAT_MODEL, None)
        .await
        .unwrap_err();
    assert_eq!(err.http_status, Some(401));
    assert!(!err.to_string().contains(KEY));

    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}

#[tokio::test]
async fn together_production_boundaries_reject_invalid_target_and_late_policy_changes() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let document = json!({"providers":[{
        "id":"together", "preset":"together-openai", "base_url":base, "api_key":KEY
    }], "model_routes":[]});
    let config = serde_json::from_value(document).unwrap();
    assert!(crate::routing::config::RouteConfigStore::from_document(config).is_err());

    let preset = crate::preset::get_builtin_preset("together-openai").unwrap();
    let overrides = serde_json::from_value(json!({
        "base_url": crate::protocol::together::BASE, "api_key":KEY
    }))
    .unwrap();
    let account = crate::preset::compile_provider_account(&preset, &overrides);
    crate::protocol::call_flow::prepare(&account).unwrap();
    let req = openai::normalize_chat_completions(json!({
        "model":CHAT_MODEL,"messages":[{"role":"user","content":"hello"}]
    }))
    .unwrap();
    let client = UpstreamClient::new(1);
    for field in ["headers", "chat_completions_path", "call_flow"] {
        let mut invalid = account.clone();
        match field {
            "headers" => { invalid.headers.insert("x-extra".into(), "forbidden".into()); }
            "chat_completions_path" => invalid.chat_completions_path = Some("/wrong".into()),
            _ => invalid.call_flow = Some(serde_json::from_value(json!({
                "call_adapter":"openai", "fingerprint_adapter":"codex_cli", "special_adapter":"none"
            })).unwrap()),
        }
        let error = client
            .execute(&invalid, &req, CHAT_MODEL, None)
            .await
            .unwrap_err();
        assert_eq!(error.http_status, Some(400));
        assert!(!error.to_string().contains(KEY));
        match client
            .execute_stream(&invalid, &req, CHAT_MODEL, None)
            .await
        {
            Err(error) => assert_eq!(error.http_status, Some(400)),
            Ok(_) => panic!("invalid Together policy must not send"),
        }
    }
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
}
