use super::*;
use crate::protocol::mimo;
use axum::{
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};

#[tokio::test]
async fn mimo_standard_chat_is_scoped_to_product_and_key() {
    for (id, key, messages, status) in [
        (mimo::METERED, "sk-fixture", false, StatusCode::OK),
        (
            mimo::PLAN,
            "tp-fixture",
            false,
            StatusCode::TOO_MANY_REQUESTS,
        ),
        (mimo::METERED, "sk-fixture", true, StatusCode::OK),
        (mimo::PLAN, "ttp-fixture", true, StatusCode::OK),
    ] {
        let base = mimo::base(Some(id)).unwrap();
        let base = if messages {
            base.replace("/v1", "/anthropic")
        } else {
            base.into()
        };
        let mut preset = crate::preset::get_builtin_preset(id).unwrap();
        mimo::select_wire(&mut preset, &base);
        let overrides = serde_json::from_value(json!({"base_url":base,"api_key":key})).unwrap();
        let mut account = crate::preset::compile_provider_account(&preset, &overrides);
        mimo::validate(Some(id), &account).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (prefix, path) = if messages {
            ("anthropic", "/anthropic/v1/messages")
        } else {
            ("v1", "/v1/chat/completions")
        };
        account.base_url = format!("http://{}/{prefix}", listener.local_addr().unwrap());
        let mock = Router::new().route(path, post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(body["model"], "fixture-model");
            if messages {
                assert_eq!(headers["x-api-key"], key);
                assert_eq!(headers["anthropic-version"], "2023-06-01");
                // The existing Anthropic adapter accumulates SSE even for buffered callers.
                assert_eq!(body["stream"], true);
                let events = [
                    json!({"type":"message_start","message":{"type":"message","role":"assistant","id":"msg_fixture","model":"fixture-model","content":[],"usage":{"input_tokens":1,"output_tokens":0}}}),
                    json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
                    json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"ok"}}),
                    json!({"type":"content_block_stop","index":0}),
                    json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":1}}),
                    json!({"type":"message_stop"}),
                ].map(|e|format!("event: {}\ndata: {e}\n\n",e["type"].as_str().unwrap())).concat();
                return ([("content-type","text/event-stream")],events).into_response();
            }
            assert_eq!(headers["authorization"], format!("Bearer {key}").as_str());
            if status.is_success() {
                (status, Json(json!({"choices":[{"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}]}))).into_response()
            } else {
                (status, Json(json!({"error":{"message":"fixture quota"}}))).into_response()
            }
        }));
        let server = tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
        let mut client = UpstreamClient::new(3);
        client.http = rquest::Client::builder().no_proxy().build().unwrap();
        let request = openai::normalize_chat_completions(json!({"model":"fixture-model",
            "messages":[{"role":"user","content":"fixture"}]}))
        .unwrap();
        let result = client
            .execute(&account, &request, "fixture-model", None)
            .await;
        if status.is_success() {
            assert_eq!(result.unwrap().text, "ok");
        } else {
            assert_eq!(result.unwrap_err().http_status, Some(429));
        }
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
    }
}
