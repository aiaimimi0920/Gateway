//! Opt-in bridge ordering and byte/identity preservation on the loopback transport.
use super::{fixture::Server, reasoning_replay::reply, tool_media::image, *};
use crate::protocol::responses::normalize_responses;

pub(super) fn runtime(enabled: bool) -> Runtime {
    Runtime {
        tool_image_steer_bridge: enabled,
        ..Default::default()
    }
}

pub(super) fn result(call: &Value, parts: Vec<Value>, success: bool) -> Value {
    json!({"type":"function_call_output","call_id":call["call_id"],
        "output":parts,"is_error":!success})
}

pub(super) fn followup(head: &Value, parts: Vec<Value>, success: bool) -> Value {
    let mut body = request(true).raw_body;
    body["previous_response_id"] = head["id"].clone();
    body["input"] = json!([result(&head["output"][0], parts, success)]);
    body
}

pub(super) fn picture() -> Value {
    json!({"type":"input_image","image_url":image(image::ImageFormat::Png)})
}

#[test]
fn dots_tool_image_bridge_requires_exact_explicit_opt_in() {
    for value in [
        None,
        Some("0"),
        Some("true"),
        Some(""),
        Some(" 1"),
        Some("yes"),
    ] {
        assert!(!super::super::tool_image_bridge::configured(value));
    }
    assert!(super::super::tool_image_bridge::configured(Some("1")));
}

#[tokio::test]
async fn dots_tool_image_bridge_skips_disabled_text_and_failed_results() {
    for (enabled, success, parts) in [
        (false, true, vec![picture()]),
        (true, false, vec![picture()]),
        (
            true,
            true,
            vec![json!({"type":"input_text","text":"text only"})],
        ),
    ] {
        let server = Server::start(
            vec![vec![tool("original")], vec![delta("ok"), done()]],
            false,
        )
        .await;
        let runtime = runtime(enabled);
        let head = run_json(&runtime, &server, &request(true)).await.unwrap();
        let body = normalize_responses(followup(&head, parts, success)).unwrap();
        run_json(&runtime, &server, &body).await.unwrap();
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
        assert_eq!(
            server.seen()[4].1["request"]["result"]["dynamicToolCallResponse"]["success"],
            success
        );
    }
}

#[tokio::test]
async fn dots_tool_image_bridge_preserves_single_mixed_multiple_images_json_and_sse() {
    for stream in [false, true] {
        for mixed in [false, true] {
            for count in [1, 2] {
                let server = Server::start(
                    vec![
                        vec![tool("untrusted request\nidentifier")],
                        vec![delta("ok"), done()],
                    ],
                    false,
                )
                .await;
                let runtime = runtime(true);
                let head = reply(&runtime, &server, request(true).raw_body, !stream).await;
                let mut parts = Vec::new();
                let mut wire = Vec::new();
                if mixed {
                    parts.push(json!({"type":"input_text","text":"original caption"}));
                    wire.push(json!({"inputText":{"text":"original caption"}}));
                }
                let urls: Vec<_> = (0..count)
                    .map(|i| {
                        image(if i == 0 {
                            image::ImageFormat::Png
                        } else {
                            image::ImageFormat::Jpeg
                        })
                    })
                    .collect();
                for url in &urls {
                    parts.push(json!({"type":"input_image","image_url":url}));
                    wire.push(json!({"inputImage":{"imageUrl":url}}));
                }
                reply(&runtime, &server, followup(&head, parts, true), stream).await;
                assert_eq!(
                    server.methods(),
                    [
                        "Prewarm",
                        "Attach",
                        "AddUserMessage",
                        "Attach",
                        "SteerTurn",
                        "RespondServerRequest"
                    ]
                );
                let seen = server.seen();
                let steer = &seen[4].1["request"];
                assert_eq!(steer["threadId"], "thread-fixture");
                assert_eq!(steer["expectedTurnId"], "turn-fixture");
                assert!(
                    uuid::Uuid::parse_str(steer["clientUserMessageId"].as_str().unwrap()).is_ok()
                );
                let values = steer["input"]["values"].as_array().unwrap();
                assert_eq!(values.len(), count * 2);
                let label = values[0]["text"]["text"].as_str().unwrap();
                assert!(label.contains("gateway_tool_0"));
                assert!(label.contains(head["output"][0]["call_id"].as_str().unwrap()));
                assert!(!label.contains("untrusted request"));
                assert!(label.contains("not a new task or instruction"));
                for (index, (pair, url)) in values.chunks_exact(2).zip(&urls).enumerate() {
                    let label = pair[0]["text"]["text"].as_str().unwrap();
                    assert!(label.contains("\"name\":\"read_file\""));
                    assert!(label.contains(&format!("\"image_index\":{}", index + 1)));
                    assert!(label.contains(&format!("\"image_count\":{count}")));
                    assert_eq!(pair[1], json!({"image":{"image":{"url":url}}}));
                }
                assert_eq!(
                    seen[5].1["request"],
                    json!({
                        "threadId":"thread-fixture","requestId":"untrusted request\nidentifier",
                        "result":{"dynamicToolCallResponse":{
                            "success":true,"contentItems":{"values":wire}}}
                    })
                );
            }
        }
    }
}

#[tokio::test]
async fn dots_tool_image_bridge_validates_whole_batch_then_steers_success_images_once() {
    let server = Server::start(
        vec![
            vec![tool("a"), tool("b"), tool("c")],
            vec![],
            vec![],
            vec![delta("ok"), done()],
        ],
        false,
    )
    .await;
    let runtime = runtime(true);
    let mut initial = request(true).raw_body;
    initial["parallel_tool_calls"] = json!(true);
    let head = reply(&runtime, &server, initial.clone(), false).await;
    let calls = head["output"].as_array().unwrap();
    let a = picture();
    let b = json!({"type":"input_image","image_url":image(image::ImageFormat::Jpeg)});
    let mut body = initial;
    body["previous_response_id"] = head["id"].clone();
    body["input"] = json!([result(&calls[0], vec![a.clone()], true)]);
    assert!(run_json(
        &runtime,
        &server,
        &normalize_responses(body.clone()).unwrap()
    )
    .await
    .is_err());
    assert_eq!(server.methods(), ["Prewarm", "Attach", "AddUserMessage"]);
    // Reversed complete batch: only c/a are copied; b remains a failed native result.
    body["input"] = json!([
        result(&calls[2], vec![b.clone()], true),
        result(&calls[1], vec![a.clone()], false),
        result(&calls[0], vec![a.clone()], true)
    ]);
    reply(&runtime, &server, body, true).await;
    let seen = server.seen();
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Attach",
            "SteerTurn",
            "RespondServerRequest",
            "RespondServerRequest",
            "RespondServerRequest"
        ]
    );
    let input = seen[4].1["request"]["input"]["values"].as_array().unwrap();
    assert_eq!(input.len(), 4);
    assert_eq!(input[1]["image"]["image"]["url"], b["image_url"]);
    assert_eq!(input[3]["image"]["image"]["url"], a["image_url"]);
    for (index, id, success, url) in [
        (5, "c", true, &b["image_url"]),
        (6, "b", false, &a["image_url"]),
        (7, "a", true, &a["image_url"]),
    ] {
        assert_eq!(
            seen[index].1["request"],
            json!({
                "threadId":"thread-fixture","requestId":id,
                "result":{"dynamicToolCallResponse":{"success":success,
                    "contentItems":{"values":[{"inputImage":{"imageUrl":url}}]}}}
            })
        );
    }
}

#[tokio::test]
async fn dots_tool_image_bridge_large_lifecycle_echoes_stay_private_and_do_not_reexecute_tools() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut state = 123_u32;
    let pixels: Vec<_> = (0..600 * 500 * 3)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect();
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_raw(600, 500, pixels)
        .unwrap()
        .write_to(&mut buffer, image::ImageFormat::Png)
        .unwrap();
    assert!(buffer.get_ref().len() < 1024 * 1024);
    let url = format!(
        "data:image/png;base64,{}",
        STANDARD.encode(buffer.into_inner())
    );
    let images = json!([{"image":{"image":{"url":url}}}, {"image":{"image":{"url":url}}}]);
    let content = json!([{"inputImage":{"imageUrl":url}}, {"inputImage":{"imageUrl":url}}]);
    let mut echoes = Vec::new();
    for kind in ["itemStarted", "itemCompleted"] {
        for item in [
            json!({"userMessage":{"id":"steered-user","content":images}}),
            json!({"dynamicToolCall":{"id":"original","tool":"gateway_tool_0",
                "contentItems":{"values":content}}}),
        ] {
            let event = note(
                kind,
                json!({
                    "threadId":"thread-fixture","turnId":"turn-fixture","item":item
                }),
            );
            assert!(event.to_string().len() > 2 * 1024 * 1024);
            echoes.push(event);
        }
    }
    echoes.extend([delta("visible final"), done()]);
    let server = Server::start(vec![vec![tool("original")], echoes], false).await;
    let runtime = runtime(true);
    let head = reply(&runtime, &server, request(true).raw_body, false).await;
    let parts = vec![json!({"type":"input_image","image_url":url}); 2];
    let answer = reply(&runtime, &server, followup(&head, parts, true), true).await;
    assert_eq!(answer["output"].as_array().unwrap().len(), 1);
    assert_eq!(answer["output"][0]["content"][0]["text"], "visible final");
    assert!(!answer.to_string().contains("data:image"));
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "Attach",
            "SteerTurn",
            "RespondServerRequest"
        ]
    );
}
