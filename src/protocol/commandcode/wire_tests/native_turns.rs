//! Native two-turn traffic goes only to the captured loopback peer.
use super::*;

async fn native_fixture(endpoint: &str, peer: &peer::Peer) -> Fixture {
    match endpoint {
        "messages" => Box::pin(Fixture::native_messages(peer)).await,
        "responses" => Box::pin(Fixture::native_responses(peer)).await,
        _ => Box::pin(Fixture::new(peer)).await,
    }
}

#[tokio::test]
async fn commandcode_native_chat_echoes_literal_entities_in_tool_roundtrips() {
    let endpoint = "chat/completions";
    for stream in [false, true] {
        let literal = "&lt;&amp;&quot;";
        let first = String::from_utf8(native::reply("chat", true, stream, true))
            .unwrap()
            .replace("杭州", literal);
        let peer = peer::Peer::raw_then(
            first.into_bytes(),
            native::reply("chat", false, stream, true),
        )
        .await;
        let fixture = Box::pin(Fixture::new(&peer)).await;
        super::super::test_support::origin(peer.origin.clone(), async {
            let mut first = public_wire::request_body(endpoint, stream);
            first["model"] = MODEL.into();
            let response = fixture.open(endpoint, first).await;
            assert_eq!(response.status(), StatusCode::OK);
            let calls = public_wire::calls(&drain(response.into_body()).await, endpoint, stream);
            assert_eq!(calls.len(), 2);
            assert!(calls.iter().all(|c| c.args["city"] == literal));
            let mut next = public_wire::followup(endpoint, stream, &calls);
            next["model"] = MODEL.into();
            let response = fixture.open(endpoint, next.clone()).await;
            let status = response.status();
            let text = drain(response.into_body()).await;
            assert_eq!(status, StatusCode::OK, "{text}");
            assert!(text.contains("合成答案"));
            assert_wire(&peer, 2, endpoint);
            let captured = peer.calls.lock().unwrap();
            let sent = &captured[1].2["messages"];
            assert_eq!(sent[1]["tool_calls"], next["messages"][1]["tool_calls"]);
            assert_eq!(sent[2], next["messages"][2]);
            assert_eq!(sent[3], next["messages"][3]);
        })
        .await;
        fixture.finish().await;
        peer.stop().await;
    }
}

#[tokio::test]
async fn commandcode_native_text_json_to_sse_replays_only_client_supplied_history() {
    for endpoint in ENDPOINTS {
        let family = if endpoint == "chat/completions" {
            "chat"
        } else {
            endpoint
        };
        let first = native::reply(family, false, false, true);
        let next = String::from_utf8(native::reply(family, false, true, true))
            .unwrap()
            .replace("合成答案", "第二轮答案");
        let peer = peer::Peer::raw_then(first, next.into_bytes()).await;
        let fixture = Box::pin(native_fixture(endpoint, &peer)).await;
        super::super::test_support::origin(peer.origin.clone(), async {
            let response = fixture.open(endpoint, body(endpoint, false)).await;
            assert_eq!(response.status(), StatusCode::OK);
            let first: Value = serde_json::from_str(&drain(response.into_body()).await).unwrap();
            let answer = match endpoint {
                "responses" => &first["output"][0]["content"][0]["text"],
                "messages" => &first["content"][0]["text"],
                _ => &first["choices"][0]["message"]["content"],
            };
            assert_eq!(answer, "合成答案");
            let history = json!([{"role":"user","content":"合成问题"},
                {"role":"assistant","content":answer},{"role":"user","content":"追问"}]);
            let field = if endpoint == "responses" {
                "input"
            } else {
                "messages"
            };
            let mut next = body(endpoint, true);
            next[field] = history.clone();
            let response = fixture.open(endpoint, next).await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                response.headers()["content-type"]
                    .to_str()
                    .unwrap()
                    .split(';')
                    .next(),
                Some("text/event-stream")
            );
            let stream = drain(response.into_body()).await;
            let delta = stream
                .lines()
                .filter_map(|line| {
                    let value: Value =
                        serde_json::from_str(line.strip_prefix("data:")?.trim_start()).ok()?;
                    match endpoint {
                        "responses" if value["type"] == "response.output_text.delta" => {
                            value["delta"].as_str()
                        }
                        "messages" if value["type"] == "content_block_delta" => {
                            value["delta"]["text"].as_str()
                        }
                        "chat/completions" => value["choices"][0]["delta"]["content"].as_str(),
                        _ => None,
                    }
                    .map(str::to_owned)
                })
                .collect::<String>();
            assert_eq!(delta, "第二轮答案");
            assert!(stream.contains(match endpoint {
                "responses" => "response.completed",
                "messages" => "message_stop",
                _ => "[DONE]",
            }));
            let rows = fixture.audits(2).await;
            assert!(rows.iter().all(|r| r.status == "completed"));
            let sent = peer.calls.lock().unwrap();
            assert_eq!(sent.len(), 2);
            assert!(sent
                .iter()
                .all(|r| r.0 == format!("/provider/v1/{endpoint}")));
            assert_ne!(sent[0].2["stream"], true);
            assert_eq!(sent[1].2["stream"], true);
            assert_eq!(sent[1].2[field], history);
        })
        .await;
        fixture.finish().await;
        peer.stop().await;
    }
}

#[tokio::test]
async fn commandcode_native_messages_and_responses_preserve_http_rejections() {
    for endpoint in ["messages", "responses"] {
        for (status, stream) in [(401, false), (402, true), (429, false), (503, true)] {
            let peer = peer::Peer::new(endpoint, false, false, status).await;
            let fixture = Box::pin(native_fixture(endpoint, &peer)).await;
            super::super::test_support::origin(peer.origin.clone(), async {
                let response = fixture.open(endpoint, body(endpoint, stream)).await;
                assert_eq!(response.status().as_u16(), status);
                let text = drain(response.into_body()).await;
                assert!(text.contains("commandcode_upstream_rejected"), "{text}");
                assert!(!text.contains("synthetic-private-error") && !text.contains(KEY));
                let rows = fixture.audits(1).await;
                assert_identity(&rows[0]);
                assert_ne!(rows[0].status, "completed");
                assert_eq!(fixture.remaining().await, 2);
                let calls = peer.calls.lock().unwrap();
                assert_eq!(calls.len(), 1);
                assert_eq!(calls[0].0, format!("/provider/v1/{endpoint}"));
            })
            .await;
            fixture.finish().await;
            peer.stop().await;
        }
    }
}
