//! Exercise analytics admission and Chat on the same client, with no external IO.
use super::*;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use std::collections::VecDeque;

#[path = "public_route.rs"]
mod public_route;

const MODEL: &str = "@cf/openai/gpt-oss-20b";
const ANALYTICS: &str = "/client/v4/graphql";

fn usage(n: u32) -> Value {
    json!({"data":{"viewer":{"accounts":[{"total":[{"sum":{"totalNeurons":n}}]}]}}})
}
fn chat_path() -> String {
    format!(
        "/client/v4/accounts/{}/ai/v1/chat/completions",
        "a".repeat(32)
    )
}

struct Peer {
    client: UpstreamClient,
    calls: Calls,
    port: u16,
    server: tokio::task::JoinHandle<()>,
}
impl Peer {
    async fn new(analytics: (StatusCode, Value), replies: Vec<Response>) -> Self {
        let calls: Calls = Arc::default();
        let captured = calls.clone();
        let replies = Arc::new(Mutex::new(VecDeque::from(replies)));
        let route = post(
            move |uri: axum::http::Uri, headers: AxumHeaders, Json(body): Json<Value>| {
                let path = uri.path().to_owned();
                captured.lock().unwrap().push((path.clone(), headers, body));
                let reply = if path == ANALYTICS {
                    (analytics.0, Json(analytics.1.clone())).into_response()
                } else {
                    replies
                        .lock()
                        .unwrap()
                        .pop_front()
                        .expect("unplanned inference")
                };
                async move { reply }
            },
        );
        let router = Router::new()
            .route(ANALYTICS, route.clone())
            .route(&chat_path(), route);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let mut client = UpstreamClient::new(3);
        client.http = rquest::Client::builder().no_proxy().build().unwrap();
        client.plain_http = client.http.clone().into();
        Self {
            calls,
            port,
            server,
            client,
        }
    }
    // Check ordering, metered account, and the exact number of inference sends.
    fn history(&self, sends: usize) -> Vec<Value> {
        let calls = self.calls.lock().unwrap();
        assert_eq!(calls.len(), 1 + sends);
        assert_eq!(calls[0].0, ANALYTICS);
        assert_eq!(calls[0].2["variables"]["account"], "a".repeat(32));
        for (i, (path, headers, body)) in calls.iter().enumerate() {
            assert_eq!(headers["authorization"], "Bearer selected-cf-token");
            if i > 0 {
                assert_eq!(path, &chat_path());
                assert_eq!(body["model"], MODEL);
            }
        }
        calls.iter().skip(1).map(|r| r.2.clone()).collect()
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn request(stream: bool) -> Value {
    json!({"model":MODEL,"stream":stream,"messages":[{"role":"user","content":"fixture"}],
        "tools":[{"type":"function","function":{"name":"lookup","description":"fixture",
            "parameters":{"type":"object","properties":{"n":{"type":"integer"}},"required":["n"]}}}]})
}
fn json_answer(msg: Value, reason: &str) -> Response {
    Json(
        json!({"id":"fixture","object":"chat.completion","model":MODEL,
        "choices":[{"index":0,"message":msg,"finish_reason":reason}]}),
    )
    .into_response()
}
fn tool_reply(stream: bool) -> Response {
    let call = json!({"type":"function","id":"tool-7","function":{"name":"lookup","arguments":"{\"n\":7}"}});
    if !stream {
        return json_answer(
            json!({"role":"assistant","content":null,"tool_calls":[call]}),
            "tool_calls",
        );
    }
    let mut first = call;
    first["index"] = 0.into();
    first["function"]["arguments"] = "{\"n\":".into();
    let mut sse = String::new();
    for (delta, reason) in [
        (
            json!({"role":"assistant","tool_calls":[first]}),
            Value::Null,
        ),
        (
            json!({"tool_calls":[{"index":0,"function":{"arguments":"7}"}}]}),
            Value::Null,
        ),
        (json!({}), json!("tool_calls")),
    ] {
        let chunk = json!({"id":"fixture","object":"chat.completion.chunk","model":MODEL,
            "choices":[{"index":0,"delta":delta,"finish_reason":reason}]});
        sse.push_str(&format!("data: {chunk}\n\n"));
    }
    sse.push_str("data: [DONE]\n\n");
    ([("content-type", "text/event-stream")], sse).into_response()
}
#[tokio::test]
async fn cloudflare_guarded_tool_result_roundtrip_from_json_and_split_sse() {
    for stream in [false, true] {
        let peer = Peer::new(
            (StatusCode::OK, usage(8_999)),
            vec![
                tool_reply(stream),
                json_answer(json!({"role":"assistant","content":"finished"}), "stop"),
            ],
        )
        .await;
        let payload = payload();
        PORT.scope(peer.port, async {
            let first = request(stream);
            let req = openai::normalize_chat_completions(first.clone()).unwrap();
            let (id, name, arguments) = if stream {
                let UpstreamStreamingResponse::Http(resp) = peer
                    .client
                    .execute_stream(&payload, &req, MODEL, None)
                    .await
                    .unwrap()
                else {
                    panic!("expected native Chat stream")
                };
                assert_eq!(resp.headers()["content-type"], "text/event-stream");
                let text = resp.text().await.unwrap();
                let mut id = String::new();
                let mut name = String::new();
                let mut arguments = String::new();
                let mut reasons = vec![];
                for line in text
                    .lines()
                    .filter_map(|l| l.strip_prefix("data: "))
                    .filter(|l| *l != "[DONE]")
                {
                    let v: Value = serde_json::from_str(line).unwrap();
                    let choice = &v["choices"][0];
                    if let Some(reason) = choice["finish_reason"].as_str() {
                        reasons.push(reason.to_owned());
                    }
                    for call in choice["delta"]["tool_calls"]
                        .as_array()
                        .into_iter()
                        .flatten()
                    {
                        assert_eq!(call["index"], 0);
                        id.push_str(call["id"].as_str().unwrap_or_default());
                        name.push_str(call["function"]["name"].as_str().unwrap_or_default());
                        arguments.push_str(call["function"]["arguments"].as_str().unwrap());
                    }
                }
                assert_eq!(reasons, ["tool_calls"]);
                assert!(text.trim_end().ends_with("data: [DONE]"));
                (id, name, arguments)
            } else {
                let resp = peer
                    .client
                    .execute(&payload, &req, MODEL, None)
                    .await
                    .unwrap();
                let [call] = resp.tool_calls.as_slice() else {
                    panic!("expected one call")
                };
                (
                    call.id.clone().unwrap(),
                    call.name.clone().unwrap(),
                    call.arguments.clone().unwrap(),
                )
            };
            assert_eq!(
                (&*id, &*name, &*arguments),
                ("tool-7", "lookup", "{\"n\":7}")
            );
            let calls =
                json!([{"type":"function","id":id,"function":{"name":name,"arguments":arguments}}]);
            let result = json!({"role":"tool","tool_call_id":id,"content":"result:7"});
            let mut next = request(false);
            next["messages"].as_array_mut().unwrap().extend([
                json!({"role":"assistant","content":null,"tool_calls":calls}),
                result.clone(),
            ]);
            let next = openai::normalize_chat_completions(next).unwrap();
            let out = peer
                .client
                .execute(&payload, &next, MODEL, None)
                .await
                .unwrap();
            assert_eq!(out.text, "finished");
            let sent = peer.history(2);
            assert_eq!(sent[0]["stream"], stream);
            assert_eq!(sent[0]["tools"], first["tools"]);
            assert_eq!(sent[1]["messages"][1]["tool_calls"], calls);
            assert_eq!(sent[1]["messages"][2], result);
        })
        .await;
    }
}

#[tokio::test]
async fn cloudflare_guard_denials_have_zero_inference_http_requests() {
    for (status, analytics, code) in [
        (
            StatusCode::OK,
            usage(9_000),
            "cloudflare_neuron_budget_paused",
        ),
        (
            StatusCode::FORBIDDEN,
            json!({"error":"fixture"}),
            "cloudflare_neuron_usage_unavailable",
        ),
        (
            StatusCode::OK,
            json!({"errors":[{"message":"fixture"}],"data":{"viewer":{"accounts":[{"total":[]}]}}}),
            "cloudflare_neuron_usage_unavailable",
        ),
        (
            StatusCode::OK,
            json!({"data":{"viewer":{"accounts":[]}}}),
            "cloudflare_neuron_usage_unavailable",
        ),
    ] {
        let peer = Peer::new((status, analytics), vec![]).await;
        let p = payload();
        PORT.scope(peer.port, async {
            let req = openai::normalize_chat_completions(request(false)).unwrap();
            let error = peer
                .client
                .execute(&p, &req, MODEL, None)
                .await
                .unwrap_err();
            assert_eq!(error.code.as_deref(), Some(code));
            peer.history(0);
        })
        .await;
    }
}

#[tokio::test]
async fn cloudflare_admitted_http_rejections_retain_status_and_wait_hint() {
    for status in [StatusCode::UNAUTHORIZED, StatusCode::TOO_MANY_REQUESTS] {
        let reply = (
            status,
            [("retry-after", "3")],
            Json(json!({"error":{"message":"fixture"}})),
        )
            .into_response();
        let peer = Peer::new((StatusCode::OK, usage(4)), vec![reply]).await;
        let p = payload();
        PORT.scope(peer.port, async {
            let req = openai::normalize_chat_completions(request(false)).unwrap();
            let error = peer
                .client
                .execute(&p, &req, MODEL, None)
                .await
                .unwrap_err();
            assert_eq!(error.http_status, Some(status.as_u16()));
            if status == StatusCode::TOO_MANY_REQUESTS {
                assert_eq!(error.upstream_retry_after_ms, Some(3_000));
            }
            peer.history(1);
        })
        .await;
    }
}
