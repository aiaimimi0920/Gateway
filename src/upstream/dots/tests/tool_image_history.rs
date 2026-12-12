//! Identity and exact-history image replay through the public normalization and loopback RPC.
use super::{
    fixture::Server,
    namespace_bridge::{body, call_at},
    reasoning_replay::{append, reply},
    tool_image_bridge::{picture, result, runtime},
    tool_media::image,
    *,
};
use crate::protocol::responses::normalize_responses;

fn last_input(server: &Server) -> Value {
    server
        .seen()
        .iter()
        .rev()
        .find(|(_, body)| {
            body["method"]
                .as_str()
                .unwrap()
                .ends_with("/AddUserMessage")
        })
        .unwrap()
        .1["request"]["input"]["values"]
        .clone()
}

#[tokio::test]
async fn dots_tool_image_namespace_reversed_batch_preserves_per_image_source_and_native_results() {
    for failed in [false, true] {
        let server = Server::start(
            vec![
                vec![call_at(0, "private-alpha"), call_at(1, "private-beta")],
                vec![],
                vec![delta("ok"), done()],
            ],
            false,
        )
        .await;
        let runtime = runtime(true);
        let mut body = body();
        body["parallel_tool_calls"] = json!(true);
        let first = reply(&runtime, &server, body.clone(), false).await;
        let a = picture();
        let b = json!({"type":"input_image","image_url":image(image::ImageFormat::Jpeg)});
        let mut outputs = vec![
            result(&first["output"][1], vec![b.clone()], !failed),
            result(&first["output"][0], vec![a.clone()], true),
        ];
        outputs[1]["output"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"type":"input_text","text":"PRIVATE_TOOL_TEXT"}));
        body["previous_response_id"] = first["id"].clone();
        body["input"] = json!([body["input"][0].clone(), outputs[0], outputs[1]]);
        reply(&runtime, &server, body, true).await;
        let seen = server.seen();
        let input = seen[4].1["request"]["input"]["values"].as_array().unwrap();
        assert_eq!(input.len(), if failed { 2 } else { 4 });
        let expected = if failed {
            vec![(0, "alpha", &a)]
        } else {
            vec![(1, "beta", &b), (0, "alpha", &a)]
        };
        for (pair, (index, namespace, picture)) in input.chunks_exact(2).zip(expected) {
            let label = pair[0]["text"]["text"].as_str().unwrap();
            assert!(label.contains(&format!("\"tool\":\"{namespace}.lookup\"")));
            assert!(label.contains(&format!("\"alias\":\"gateway_tool_{index}\"")));
            assert!(label.contains(first["output"][index]["call_id"].as_str().unwrap()));
            assert!(label.contains("\"image_index\":1"));
            assert!(label.contains("\"type\":\"function\""));
            assert!(!label.contains("PRIVATE_TOOL_TEXT") && !label.contains("private-"));
            assert_eq!(pair[1]["image"]["image"]["url"], picture["image_url"]);
        }
        assert_eq!(seen[5].1["request"]["requestId"], "private-beta");
        assert_eq!(
            seen[5].1["request"]["result"]["dynamicToolCallResponse"]["success"],
            !failed
        );
        assert_eq!(seen[6].1["request"]["requestId"], "private-alpha");
        assert_eq!(
            seen[6].1["request"]["result"]["dynamicToolCallResponse"]["contentItems"]["values"][0],
            json!({"inputText":{"text":"PRIVATE_TOOL_TEXT"}})
        );
        assert_eq!(
            seen[5].1["request"]["result"]["dynamicToolCallResponse"]["contentItems"]["values"],
            json!([{"inputImage":{"imageUrl":b["image_url"]}}])
        );
        assert_eq!(
            seen[6].1["request"]["result"]["dynamicToolCallResponse"]["contentItems"]["values"],
            json!([{"inputText":{"text":"PRIVATE_TOOL_TEXT"}}, {"inputImage":{"imageUrl":a["image_url"]}}])
        );
    }
}

#[tokio::test]
async fn dots_tool_image_full_history_replays_only_confirmed_sources_and_preserves_latest_user_input(
) {
    for stream in [false, true] {
        for enabled in [false, true] {
            for success in [false, true] {
                let server = Server::start(
                    vec![
                        vec![call_at(0, "original")],
                        vec![delta("RECEIVED"), done()],
                        vec![delta("first review"), done()],
                        vec![delta("second review"), done()],
                    ],
                    false,
                )
                .await;
                let runtime = runtime(enabled);
                let mut body = body();
                let user_image =
                    json!({"type":"input_image","image_url":image(image::ImageFormat::Jpeg)});
                body["input"][1]["content"] = json!([
                    {"type":"input_text","text":"initial"}, user_image
                ]);
                let head = reply(&runtime, &server, body.clone(), stream).await;
                let picture = picture();
                append(
                    &mut body,
                    &head,
                    result(
                        &head["output"][0],
                        vec![
                            json!({"type":"input_text","text":"PRIVATE_TOOL_TEXT"}),
                            picture.clone(),
                        ],
                        success,
                    ),
                );
                body["previous_response_id"] = head["id"].clone();
                let ack = reply(&runtime, &server, body.clone(), !stream).await;
                append(
                    &mut body,
                    &ack,
                    json!({"role":"user","content":"read earlier"}),
                );
                body["previous_response_id"] = ack["id"].clone();
                let mut tampered = body.clone();
                tampered["input"][3]["output"][0]["text"] = json!("tampered");
                let count = server.seen().len();
                let error = run_json(&runtime, &server, &normalize_responses(tampered).unwrap())
                    .await
                    .unwrap_err();
                assert_eq!(error.code.as_deref(), Some("dots_history_mismatch"));
                assert_eq!(server.seen().len(), count);
                let first = reply(&runtime, &server, body.clone(), stream).await;
                let input = last_input(&server);
                assert_eq!(
                    input.as_array().unwrap().len(),
                    if enabled && success { 3 } else { 1 }
                );
                assert_eq!(
                    input.as_array().unwrap().last().unwrap(),
                    &json!({"text":{"text":"read earlier"}})
                );
                assert!(!input.to_string().contains("PRIVATE_TOOL_TEXT"));
                assert!(!input
                    .to_string()
                    .contains(user_image["image_url"].as_str().unwrap()));
                if enabled && success {
                    assert!(input[0]["text"]["text"]
                        .as_str()
                        .unwrap()
                        .contains("\"tool\":\"alpha.lookup\""));
                    assert!(input[0]["text"]["text"]
                        .as_str()
                        .unwrap()
                        .contains("\"observation\":\"historical\""));
                    assert_eq!(input[1]["image"]["image"]["url"], picture["image_url"]);
                }
                append(
                    &mut body,
                    &first,
                    json!({"role":"user","content":"read earlier"}),
                );
                body["previous_response_id"] = first["id"].clone();
                reply(&runtime, &server, body, !stream).await;
                assert_eq!(
                    last_input(&server),
                    input,
                    "no accumulating compatibility copies"
                );
                assert_eq!(
                    server
                        .methods()
                        .iter()
                        .filter(|m| *m == "SteerTurn")
                        .count(),
                    usize::from(enabled && success)
                );
                assert_eq!(
                    server.methods().iter().filter(|m| *m == "Prewarm").count(),
                    1
                );
            }
        }
    }
}

#[tokio::test]
async fn dots_tool_image_delta_result_then_full_history_retains_confirmed_source() {
    for stream in [false, true] {
        let server = Server::start(
            vec![
                vec![call_at(0, "original")],
                vec![delta("RECEIVED"), done()],
                vec![delta("review"), done()],
            ],
            false,
        )
        .await;
        let runtime = runtime(true);
        let mut body = body();
        let first = reply(&runtime, &server, body.clone(), stream).await;
        let picture = picture();
        let output = result(&first["output"][0], vec![picture.clone()], true);
        append(&mut body, &first, output.clone());
        body["previous_response_id"] = first["id"].clone();
        let mut delta_body = body.clone();
        delta_body["input"] = json!([body["input"][0].clone(), output]);
        let ack = reply(&runtime, &server, delta_body, !stream).await;
        append(
            &mut body,
            &ack,
            json!({"role":"user","content":"read earlier"}),
        );
        body["previous_response_id"] = ack["id"].clone();
        reply(&runtime, &server, body, stream).await;
        let input = last_input(&server);
        assert_eq!(input.as_array().unwrap().len(), 3);
        let label = input[0]["text"]["text"].as_str().unwrap();
        assert!(label.contains("\"tool\":\"alpha.lookup\""));
        assert!(label.contains(first["output"][0]["call_id"].as_str().unwrap()));
        assert!(label.contains("\"observation\":\"historical\""));
        assert_eq!(input[1]["image"]["image"]["url"], picture["image_url"]);
        assert_eq!(input[2], json!({"text":{"text":"read earlier"}}));
        assert_eq!(
            server.methods(),
            [
                "Prewarm",
                "Attach",
                "AddUserMessage",
                "Attach",
                "SteerTurn",
                "RespondServerRequest",
                "Attach",
                "AddUserMessage",
            ]
        );
    }
}

#[tokio::test]
async fn dots_tool_image_delta_has_no_media_cache() {
    let server = Server::start(
        vec![vec![call_at(0, "original")], vec![done()], vec![done()]],
        false,
    )
    .await;
    let runtime = runtime(true);
    let mut body = body();
    let first = reply(&runtime, &server, body.clone(), false).await;
    append(
        &mut body,
        &first,
        result(&first["output"][0], vec![picture()], true),
    );
    body["previous_response_id"] = first["id"].clone();
    let head = reply(&runtime, &server, body.clone(), false).await;
    body["previous_response_id"] = head["id"].clone();
    body["input"] = json!([body["input"][0].clone(), {"role":"user","content":"next"}]);
    reply(&runtime, &server, body, true).await;
    assert_eq!(last_input(&server), json!([{"text":{"text":"next"}}]));
}

#[tokio::test]
async fn dots_tool_image_custom_source_is_explicit_without_copying_custom_input() {
    let mut event = call_at(0, "private-request");
    event["result"]["serverRequest"]["itemToolCall"]["params"]["arguments"] =
        json!({"input":"PRIVATE_CUSTOM_INPUT"});
    let server = Server::start(vec![vec![event], vec![done()]], false).await;
    let runtime = runtime(true);
    let mut body = json!({
        "model":"fixture-model",
        "tools":[{"type":"custom","name":"read_picture","format":{"type":"text"}}],
        "input":[{"role":"user","content":"read"}],
    });
    let first = reply(&runtime, &server, body.clone(), false).await;
    body["previous_response_id"] = first["id"].clone();
    body["input"] = json!([{
        "type":"custom_tool_call_output","call_id":first["output"][0]["call_id"],
        "output":[picture()],
    }]);
    reply(&runtime, &server, body, true).await;
    let seen = server.seen();
    let label = seen[4].1["request"]["input"]["values"][0]["text"]["text"]
        .as_str()
        .unwrap();
    assert!(label.contains("\"type\":\"custom\""));
    assert!(label.contains("\"name\":\"read_picture\""));
    assert!(label.contains("\"namespace\":null"));
    assert!(!label.contains("PRIVATE_CUSTOM_INPUT") && !label.contains("private-request"));
}
