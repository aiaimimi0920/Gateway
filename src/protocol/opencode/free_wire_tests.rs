//! Anonymous lane contracts through normalize → route → send → preflight → completion guard.
use super::*;
#[path = "free_wire_fixtures.rs"]
mod fixtures;
use fixtures::{request, sse};

const MODEL: &str = "big-pickle";
const ENDPOINTS: [&str; 3] = ["chat/completions", "responses", "messages"];

async fn fixture(peer: &MockPeer) -> Fixture {
    Fixture::with_routes(peer, json!({
        "providers":[{"id":FREE_PRESET,"preset":FREE_PRESET,"base_url":METERED_BASE,
            "explicit_credentials_only":true,"request_wait":{"mode":"disabled"},"supported_models":[MODEL],
            "credentials":[{"id":format!("free-acc-{}", uuid::Uuid::new_v4()),"api_key":"public","supported_models":[MODEL]}]}],
        "model_routes":[{"pattern":MODEL,"provider_ids":[FREE_PRESET],"priority":10,"enabled":true}]
    }), &[MODEL]).await
}

fn endpoint(path: &str) -> &str {
    path.strip_prefix("/inference/openai/v1/")
        .or_else(|| path.strip_prefix("/inference/anthropic/v1/"))
        .unwrap()
}

fn wire_name<'a>(endpoint: &str, body: &'a Value) -> &'a str {
    if endpoint == "chat/completions" {
        body["tools"][0]["function"]["name"].as_str().unwrap()
    } else {
        body["tools"][0]["name"].as_str().unwrap()
    }
}

fn assert_envelope(endpoint: &str, headers: &HeaderMap, body: &Value) {
    assert!(!headers.contains_key("cookie"));
    assert_eq!(body["stream"], true);
    let project = headers["x-opencode-project"].to_str().unwrap();
    assert!(project.len() == 40 && project.bytes().all(|b| b.is_ascii_hexdigit()));
    let tools = body["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 14);
    let name = wire_name(endpoint, body);
    assert!(name.starts_with("mcp_"));
    for tool in tools {
        match endpoint {
            "chat/completions" => {
                assert_eq!(tool["type"], "function");
                assert!(tool["function"]["name"].is_string());
                assert!(tool["function"]["parameters"].is_object());
                assert!(tool.get("name").is_none());
            }
            "responses" => {
                assert_eq!(tool["type"], "function");
                assert!(tool["name"].is_string());
                assert!(tool["parameters"].is_object());
                assert!(tool.get("function").is_none());
            }
            "messages" => {
                assert!(tool["name"].is_string());
                assert!(tool["input_schema"].is_object());
                assert!(tool.get("function").is_none());
            }
            _ => unreachable!(),
        }
    }
    if endpoint == "messages" {
        assert_eq!(headers["x-api-key"], "public");
        assert!(!headers.contains_key("authorization"));
        assert_eq!(headers["anthropic-version"], ANTHROPIC_VERSION);
        assert_eq!(body["max_tokens"], 16);
        assert_eq!(
            &body["system"].as_array().unwrap()[1..],
            request(endpoint)["system"].as_array().unwrap()
        );
        assert_eq!(body["messages"][0]["content"][0]["name"], name);
        assert_eq!(body["tool_choice"], json!({"type":"auto"}));
    } else {
        assert_eq!(headers["authorization"], "Bearer public");
        assert_eq!(body["tool_choice"], "auto");
        if endpoint == "responses" {
            assert_eq!(body["max_output_tokens"], 16);
            assert_eq!(body["tools"][0]["strict"], true);
            assert_eq!(body["input"][0]["name"], name);
            assert_eq!(body["input"][0]["call_id"], "old_call");
        } else {
            assert_eq!(body["max_completion_tokens"], 16);
            assert!(body.get("max_tokens").is_none());
            assert_eq!(body["stream_options"]["include_usage"], true);
            assert_eq!(body["messages"][0]["role"], "developer");
            assert_eq!(
                &body["messages"][0]["content"].as_array().unwrap()[1..],
                request(endpoint)["messages"][0]["content"]
                    .as_array()
                    .unwrap()
            );
            assert_eq!(body["messages"][1], request(endpoint)["messages"][1]);
            assert_eq!(
                body["messages"][2]["tool_calls"][0]["function"]["name"],
                name
            );
        }
    }
}

fn terminal(endpoint: &str) -> &'static str {
    match endpoint {
        "chat/completions" => "[DONE]",
        "responses" => "\"type\":\"response.completed\"",
        "messages" => "\"type\":\"message_stop\"",
        _ => unreachable!(),
    }
}

#[tokio::test]
async fn opencode_free_three_endpoint_streams_preserve_tools_budgets_and_system_blocks() {
    let peer = MockPeer::start(|path, headers, body| {
        let endpoint = endpoint(path);
        assert_envelope(endpoint, headers, body);
        (
            200,
            "text/event-stream",
            sse(endpoint, wire_name(endpoint, body)),
        )
    })
    .await;
    test_support::origin(peer.origin.clone(), async {
        let fx = fixture(&peer).await;
        for endpoint in ENDPOINTS {
            let (status, text) = fx.call_with_headers(endpoint, &[], request(endpoint)).await;
            assert_eq!(status, StatusCode::OK, "{endpoint}: {text}");
            assert!(
                text.contains("\"name\":\"lookup_weather\""),
                "{endpoint}: {text}"
            );
            assert!(text.contains(terminal(endpoint)), "{endpoint}: {text}");
            assert!(
                !text.contains("mcp_") && !text.contains("\"error\""),
                "{endpoint}: {text}"
            );
        }
        assert_eq!(peer.calls.lock().unwrap().len(), 3);
        fx.finish().await;
    })
    .await;
    peer.stop().await;
}

#[tokio::test]
async fn opencode_free_unknown_and_injected_tools_fail_without_a_success_terminal_or_replay() {
    let peer = MockPeer::start(|path, _, body| {
        let endpoint = endpoint(path);
        if body["tools"].as_array().unwrap().len() == 13 {
            let expected = if endpoint == "messages" {
                json!({"type":"none"})
            } else {
                json!("none")
            };
            assert_eq!(body["tool_choice"], expected);
        }
        (200, "text/event-stream", sse(endpoint, "shell"))
    })
    .await;
    test_support::origin(peer.origin.clone(), async {
        for endpoint in ENDPOINTS {
            for with_tools in [true, false] {
                // A real protocol failure feeds provider health; isolate cases so one
                // intentional failure cannot suppress the next route attempt.
                let fx = fixture(&peer).await;
                let mut body = request(endpoint);
                if !with_tools {
                    body.as_object_mut().unwrap().remove("tools");
                    // Keep these requests independent of prior caller tool history.
                    if endpoint == "responses" {
                        body["input"] = json!("hi");
                    } else {
                        body["messages"] = json!([{"role":"user","content":"hi"}]);
                    }
                }
                let before = peer.calls.lock().unwrap().len();
                let (status, bytes, stream_failed) =
                    fx.call_stream_with_headers(endpoint, &[], body).await;
                let text = String::from_utf8_lossy(&bytes);
                assert_eq!(status, StatusCode::OK, "{endpoint}: {text}");
                assert!(
                    stream_failed,
                    "{endpoint}: stream should fail closed: {text}"
                );
                assert!(
                    !text.contains("\"name\":\"shell\"") && !text.contains(terminal(endpoint)),
                    "{endpoint}: {text}"
                );
                assert_eq!(peer.calls.lock().unwrap().len(), before + 1);
                fx.finish().await;
            }
        }
        assert_eq!(peer.calls.lock().unwrap().len(), ENDPOINTS.len() * 2);
    })
    .await;
    peer.stop().await;
}

#[tokio::test]
async fn opencode_free_rejects_nonstreaming_and_unsupported_tools_before_http_send() {
    let peer = MockPeer::start(|_, _, _| panic!("invalid requests must not reach upstream")).await;
    test_support::origin(peer.origin.clone(), async {
        let fx = fixture(&peer).await;
        for endpoint in ENDPOINTS {
            for stream in [None, Some(false)] {
                let mut body = request(endpoint);
                body.as_object_mut().unwrap().remove("stream");
                if let Some(stream) = stream {
                    body["stream"] = json!(stream);
                }
                let (status, text) = fx.call_with_headers(endpoint, &[], body).await;
                assert_eq!(status, StatusCode::BAD_REQUEST, "{endpoint}: {text}");
                assert!(
                    text.contains("opencode_free_chat_stream_required"),
                    "{text}"
                );
            }
            let mut body = request(endpoint);
            body["tool_choice"] = match endpoint {
                "chat/completions" => json!({"type":"function","function":{"name":"shell"}}),
                "responses" => json!({"type":"function","name":"shell"}),
                _ => json!({"type":"tool","name":"shell"}),
            };
            let (status, text) = fx.call_with_headers(endpoint, &[], body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{endpoint}: {text}");
            assert!(
                text.contains("opencode_free_tool_choice_unsupported"),
                "{text}"
            );
        }
        for tool in [
            json!({"type":"web_search"}),
            json!({"type":"custom","name":"shell","format":{"type":"text"}}),
            json!({"type":"function","function":{"name":"nested","parameters":{"type":"object"}}}),
        ] {
            let mut body = request("responses");
            body["tools"] = json!([tool]);
            let (status, text) = fx.call_with_headers("responses", &[], body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{text}");
        }
        let mut custom_message_tool = request("messages");
        custom_message_tool["tools"][0]["type"] = json!("custom");
        let (status, _) = fx
            .call_with_headers("messages", &[], custom_message_tool)
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(peer.calls.lock().unwrap().is_empty());
        fx.finish().await;
    })
    .await;
    peer.stop().await;
}
