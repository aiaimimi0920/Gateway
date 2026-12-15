use super::*;
use crate::{
    protocol::openai,
    upstream::{
        client::UpstreamClient, common::RequestPlan, response_types::UpstreamStreamingResponse,
    },
};
use axum::{
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use futures::TryStreamExt;
use serde_json::{json, Value};

#[cfg(feature = "runtime-defaults")]
#[path = "pipeline_tests.rs"]
mod pipeline;

tokio::task_local! { static PORT:u16; }
pub(super) fn transport(mut plan: RequestPlan) -> RequestPlan {
    let path = url::Url::parse(&plan.url).unwrap();
    assert_eq!(path.path(), "/v2/chat/completions");
    plan.url = format!("http://127.0.0.1:{}{}", PORT.get(), path.path());
    plan
}
fn account(region: Region) -> ProviderAccountPayload {
    let preset = crate::preset::get_builtin_preset(region.id()).unwrap();
    let key = json!({"uid":"fixture-id","accessToken":"fixture-token","realm":if region==Region::Cn {"cn"} else {"global"}});
    let overrides =
        serde_json::from_value(json!({"base_url":region.base(),"api_key":key.to_string()}))
            .unwrap();
    crate::preset::compile_provider_account(&preset, &overrides)
}
#[test]
fn workbuddy_rejects_wrong_realm_injection_and_refresh_material() {
    for value in [
        json!({"realm":"global","uid":"id","accessToken":"x"}),
        json!({"realm":"cn","uid":"id","accessToken":"x\ny"}),
        json!({"realm":"cn","uid":"id","accessToken":"x","refreshToken":"no"}),
    ] {
        assert!(headers(Region::Cn, &value.to_string()).is_err());
    }
}
#[cfg(feature = "family-openai-compatible-official-api")]
#[test]
fn workbuddy_tools_and_invalid_controls() {
    let p = account(Region::Global);
    let mut body = json!({"model":"fixture","messages":[{"role":"user","content":"ok"}],
      "tools":[{"type":"function","function":{"name":"lookup","parameters":{"type":"object"}}}],
      "tool_choice":{"type":"function","function":{"name":"lookup"}},"max_completion_tokens":27});
    let build = |value| {
        UpstreamClient::build_request_plan(
            &p,
            &openai::normalize_chat_completions(value).unwrap(),
            "fixture",
            false,
        )
    };
    let plan = build(body.clone()).unwrap();
    assert_eq!(plan.url, "https://www.workbuddy.ai/v2/chat/completions");
    let raw = plan.body.unwrap();
    assert_eq!(raw["tool_choice"], "lookup");
    assert_eq!(raw["messages"][0]["role"], "system");
    assert_eq!(raw["max_tokens"], 27);
    assert!(raw.get("max_completion_tokens").is_none());
    body["messages"]
        .as_array_mut()
        .unwrap()
        .push(json!({"role":"assistant","content":"","tool_calls":[
        {"id":"id","type":"function","function":{"name":"lookup","arguments":"{}"}}]}));
    assert!(build(body.clone()).is_err());
    body["messages"]
        .as_array_mut()
        .unwrap()
        .push(json!({"role":"tool","content":"result","tool_call_id":"id"}));
    assert!(build(body.clone()).is_ok());
    body["store"] = json!(true);
    assert!(build(body).is_err());
}

fn sse(parts: Vec<Value>) -> String {
    let mut out = parts
        .into_iter()
        .map(|v| format!("data: {v}\n\n"))
        .collect::<String>();
    out.push_str("data: [DONE]\n\n");
    out
}
fn text() -> String {
    sse(vec![
        json!({"choices":[{"index":0,"delta":{"content":"合成答案"},"finish_reason":"stop"}]}),
        json!({"choices":[],"usage":{"prompt_tokens":2,"completion_tokens":3,"total_tokens":5}}),
    ])
}
fn tools(args: &str) -> String {
    sse(vec![
        json!({"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_1","type":"function",
        "function":{"name":"lookup","arguments":"{"}}]}}]}),
        json!({"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":args}}]},"finish_reason":"tool_calls"}]}),
    ])
}
async fn peer(headers: HeaderMap, Json(body): Json<Value>) -> axum::response::Response {
    assert_eq!(headers["authorization"], "Bearer fixture-token");
    assert_eq!(headers["x-user-id"], "fixture-id");
    assert_eq!(headers["x-private-data"], "true");
    assert!(!headers.contains_key("cookie") && !headers.contains_key("x-refresh-token"));
    assert!(uuid::Uuid::parse_str(headers["x-conversation-id"].to_str().unwrap()).is_ok());
    assert_eq!(body["stream"], true);
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert!(!body.to_string().contains("fixture-token"));
    let data = match body["model"].as_str().unwrap() {
        "limited" => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [("retry-after", "9")],
                "sensitive",
            )
                .into_response()
        }
        "truncated" => text().replace("data: [DONE]\n\n", ""),
        "tools" => tools("\"a\":1}"),
        "broken" => tools(""),
        _ => text(),
    };
    ([("content-type", "text/event-stream")], data).into_response()
}

#[cfg(feature = "family-openai-compatible-official-api")]
#[tokio::test]
async fn workbuddy_http_stream_buffer_usage_errors_and_tools() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new().route("/v2/chat/completions", post(peer)),
        )
        .await
        .unwrap()
    });
    PORT.scope(port, async {
        let mut client = UpstreamClient::new(5);
        client.http = rquest::Client::builder().no_proxy().build().unwrap();
        for r in REGIONS {
            let p = account(r);
            let req = openai::normalize_chat_completions(
                json!({"model":"fixture","messages":[{"role":"user","content":"hi"}]}),
            )
            .unwrap();
            let reply = client.execute(&p, &req, "fixture", None).await.unwrap();
            assert_eq!(reply.text, "合成答案");
            assert_eq!(reply.usage.unwrap().total_tokens, 5);
            let reply = client.execute(&p, &req, "tools", None).await.unwrap();
            assert!(reply.usage.is_none());
            assert_eq!(reply.tool_calls[0].arguments.as_deref(), Some("{\"a\":1}"));
            let err = client.execute(&p, &req, "limited", None).await.unwrap_err();
            assert_eq!(err.http_status, Some(429));
            assert!(!err.message.contains("sensitive"));
            for model in ["fixture", "truncated", "broken"] {
                let UpstreamStreamingResponse::NativeEvents(stream) =
                    client.execute_stream(&p, &req, model, None).await.unwrap()
                else {
                    panic!()
                };
                let frames = stream.try_collect::<Vec<_>>().await;
                if model == "fixture" {
                    assert!(String::from_utf8(frames.unwrap().concat())
                        .unwrap()
                        .contains("[DONE]"));
                } else {
                    assert!(frames.is_err());
                    assert!(client.execute(&p, &req, model, None).await.is_err());
                }
            }
        }
    })
    .await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
