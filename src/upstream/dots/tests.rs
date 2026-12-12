//! 全部凭据为夹具值；HTTP 只发往夹具绑定的回环端口。
mod cache;
mod continuation;
mod events;
pub(super) mod fixture;
mod hosted_search;
mod isolation;
mod namespace_batches;
mod namespace_bridge;
mod reasoning_replay;
mod reasoning_states;
mod runtime;
mod stream_errors;
mod streaming;
mod timeout;
mod timestamps;
mod tool_image_bridge;
mod tool_image_bridge_failures;
mod tool_image_history;
mod tool_image_history_boundaries;
mod tool_media;
mod tool_recovery;
mod usage_pipeline;

use super::*;
use crate::protocol::canonical::CanonicalRelayRequest;
use serde_json::{json, Value};

const CALLER: &str = "dots-fixture-caller";

pub(super) async fn with_caller<T>(future: impl std::future::Future<Output = T>) -> T {
    crate::upstream::request_identity_context::within(
        crate::upstream::request_identity_context::Context {
            caller_scope: CALLER.into(),
            ..Default::default()
        },
        future,
    )
    .await
}

pub(super) fn payload() -> ProviderAccountPayload {
    serde_json::from_value(json!({
        "adapter":"dots_compatible",
        "api_key":"fixture-token",
        "auth_mode":"dots_access_token",
        "base_url":"https://codex-cloud-backend.chatgpt.com",
        "headers":{"ChatGPT-Account-Id":"fixture-account"}
    }))
    .unwrap()
}

pub(super) fn request(tools: bool) -> CanonicalRelayRequest {
    let mut body = json!({"model":"fixture-model","input":"hello"});
    if tools {
        body["tools"] = json!([{
            "type":"function","name":"read_file","description":"Read fixture file",
            "parameters":{"type":"object","properties":{"path":{"type":"string"}}}
        }]);
    }
    crate::protocol::responses::normalize_responses(body).unwrap()
}

async fn run_json(
    runtime: &Runtime,
    server: &fixture::Server,
    request: &CanonicalRelayRequest,
) -> Result<Value, GatewayError> {
    with_caller(runtime.execute_json_at(
        &rquest::Client::builder().no_proxy().build().unwrap(),
        Duration::from_secs(3),
        "account-a",
        &payload(),
        request,
        "fixture-model",
        &server.url,
    ))
    .await
}

pub(super) fn continued(
    calls: &[crate::protocol::canonical::CanonicalToolCall],
) -> CanonicalRelayRequest {
    let mut req = request(true);
    req.raw_body["input"] = Value::Array(
        calls
            .iter()
            .map(|call| {
                json!({
                    "type":"function_call_output","call_id":call.id,"output":"fixture output"
                })
            })
            .collect(),
    );
    crate::protocol::responses::normalize_responses(req.raw_body).unwrap()
}

fn note(kind: &str, params: Value) -> Value {
    json!({"result":{"notification":{kind:{"params":params}}}})
}

pub(super) fn delta(text: &str) -> Value {
    note(
        "itemAgentMessageDelta",
        json!({
            "threadId":"thread-fixture","turnId":"turn-fixture","itemId":"message-fixture","delta":text
        }),
    )
}

pub(super) fn done() -> Value {
    note(
        "turnCompleted",
        json!({
            "threadId":"thread-fixture","turn":{"id":"turn-fixture","status":"TURN_STATUS_COMPLETED"}
        }),
    )
}

pub(super) fn tool(id: &str) -> Value {
    json!({"result":{"serverRequest":{"itemToolCall":{
        "id":{"string":id},
        "params":{"threadId":"thread-fixture","turnId":"turn-fixture",
            "tool":"gateway_tool_0","callId":id,"arguments":{"path":"fixture.txt"}}
    }}}})
}

fn tool_lifecycle(kind: &str, alias: &str) -> Value {
    let mut item = json!({
        "startedAtMs":"1796867150000",
        "dynamicToolCall":{
            "id":"call-fixture","tool":alias,"arguments":{"path":"fixture.txt"},
            "status":"fixture"
        }
    });
    if kind == "itemCompleted" {
        item["completedAtMs"] = json!("1796867151000");
        item["dynamicToolCall"]["contentItems"] = json!({"values":[]});
        item["dynamicToolCall"]["durationMs"] = json!("1000");
    }
    note(
        kind,
        json!({"threadId":"thread-fixture","turnId":"turn-fixture","item":item}),
    )
}
