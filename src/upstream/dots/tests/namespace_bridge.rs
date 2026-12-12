//! Exercises the public Responses wire and the real ASB transport against a loopback server.
use super::{fixture::Server, *};
use crate::protocol::{dots::TEST_DESKTOP_TOOLS, responses::normalize_responses};
use futures::StreamExt;

pub(super) fn body() -> Value {
    let group = |name| {
        json!({"type":"namespace","name":name,"description":"Fixture group","tools":[{
            "type":"function","name":"lookup","description":"Return a fixture value","strict":false,
            "parameters":{"type":"object","properties":{"path":{"type":"string"}}}
        }]})
    };
    json!({
        "model":"fixture-model","parallel_tool_calls":false,"store":false,
        "input":[{"type":"additional_tools","role":"developer","id":"fixture",
                  "tools":[group("alpha"),group("beta")]},
                 {"role":"user","content":"Look up a fixture value"}]
    })
}

pub(super) fn call_at(alias: usize, id: &str) -> Value {
    let mut event = tool(id);
    event["result"]["serverRequest"]["itemToolCall"]["params"]["tool"] =
        json!(format!("gateway_tool_{alias}"));
    event
}

fn output(call: &Value) -> Value {
    json!({"type":"function_call_output","call_id":call["call_id"],"output":"fixture output"})
}

#[tokio::test]
async fn dots_namespace_bridge_keeps_same_thread_and_restores_identity_over_json_and_sse() {
    TEST_DESKTOP_TOOLS
        .scope(true, async {
            let mut final_text = delta("fixture complete");
            final_text["result"]["notification"]["itemAgentMessageDelta"]["params"]["itemId"] =
                json!("final-message");
            let server = Server::start(
                vec![
                    vec![delta("checking"), call_at(1, "server-beta")],
                    vec![call_at(0, "server-alpha")],
                    vec![final_text, done()],
                ],
                false,
            )
            .await;
            let runtime = Runtime::default();
            let mut body = body();
            let request = normalize_responses(body.clone()).unwrap();
            let first = run_json(&runtime, &server, &request).await.unwrap();
            let call = &first["output"][1];
            assert_eq!(call["namespace"], "beta");
            assert_eq!(call["name"], "lookup");
            assert!(call["call_id"].as_str().unwrap().starts_with("call_dots_"));
            let seen = server.seen();
            let specs = &seen[0].1["request"]["dynamicTools"]["values"];
            assert_eq!(specs[0]["function"]["name"], "gateway_tool_0");
            assert_eq!(specs[1]["function"]["name"], "gateway_tool_1");
            assert_eq!(
                specs[1]["function"]["inputSchema"],
                body["input"][0]["tools"][1]["tools"][0]["parameters"]
            );
            assert!(seen[0].1["request"].get("baseInstructions").is_none());
            let hist = body["input"].as_array_mut().unwrap();
            hist.extend(first["output"].as_array().unwrap().iter().cloned());
            hist.push(output(call));

            let mut tampered = body.clone();
            tampered["input"][3]["namespace"] = json!("alpha");
            let error = run_json(&runtime, &server, &normalize_responses(tampered).unwrap())
                .await
                .unwrap_err();
            assert_eq!(error.code.as_deref(), Some("dots_history_mismatch"));
            let mut changed_registry = body.clone();
            changed_registry["input"][0]["tools"]
                .as_array_mut()
                .unwrap()
                .swap(0, 1);
            let error = run_json(
                &runtime,
                &server,
                &normalize_responses(changed_registry).unwrap(),
            )
            .await
            .unwrap_err();
            assert_eq!(error.code.as_deref(), Some("dots_continuation_missing"));
            assert_eq!(server.seen().len(), 3);

            body["stream"] = json!(true);
            let request = normalize_responses(body.clone()).unwrap();
            let (frames, error) = stream(&runtime, &server, &request).await;
            assert!(error.is_none());
            let done = frames
                .iter()
                .find(|frame| frame["type"] == "response.output_item.done")
                .unwrap();
            let second = &done["item"];
            assert_eq!(second["namespace"], "alpha");
            assert_eq!(second["name"], "lookup");
            assert_ne!(second["call_id"], call["call_id"]);
            assert_eq!(frames.last().unwrap()["response"]["output"][0], *second);

            let mut tail = json!({
                "model":"fixture-model","store":false,"parallel_tool_calls":false,
                "previous_response_id":frames.last().unwrap()["response"]["id"],
                "input":[body["input"][0], output(second)]
            });
            let req = normalize_responses(tail.clone()).unwrap();
            let final_answer = run_json(&runtime, &server, &req).await.unwrap();
            assert_eq!(
                final_answer["output"][0]["content"][0]["text"],
                "fixture complete"
            );
            let seen = server.seen();
            assert_eq!(
                server.methods(),
                [
                    "Prewarm",
                    "Attach",
                    "AddUserMessage",
                    "Attach",
                    "RespondServerRequest",
                    "Attach",
                    "RespondServerRequest"
                ]
            );
            for (index, id) in [(4, "server-beta"), (6, "server-alpha")] {
                assert_eq!(seen[index].1["request"]["threadId"], "thread-fixture");
                assert_eq!(seen[index].1["request"]["requestId"], id);
                assert_eq!(seen[index].0["authorization"], "Bearer fixture-token");
            }
            tail["input"][1]["output"] = json!("replay");
            let req = normalize_responses(tail).unwrap();
            assert!(run_json(&runtime, &server, &req).await.is_err());
            assert_eq!(server.seen().len(), 7);
        })
        .await;
}

#[tokio::test]
async fn dots_namespace_bridge_reports_excess_parallel_tool_and_keeps_first_call() {
    TEST_DESKTOP_TOOLS
        .scope(true, async {
            let server = Server::start(
                vec![vec![call_at(0, "first"), call_at(1, "second")], vec![]],
                false,
            )
            .await;
            let runtime = Runtime::default();
            let mut body = body();
            body["stream"] = json!(true);
            let request = normalize_responses(body).unwrap();
            let (frames, error) = stream(&runtime, &server, &request).await;
            assert!(error.is_none(), "{error:?}");
            let output = frames.last().unwrap()["response"]["output"]
                .as_array()
                .unwrap();
            assert_eq!(output.len(), 1);
            assert_eq!(output[0]["namespace"], "alpha");
            let seen = server.seen();
            let reply = &seen[3].1["request"];
            assert_eq!(reply["requestId"], "second");
            assert_eq!(reply["result"]["dynamicToolCallResponse"]["success"], false);
            assert_eq!(
                server.methods(),
                [
                    "Prewarm",
                    "Attach",
                    "AddUserMessage",
                    "RespondServerRequest"
                ]
            );
        })
        .await;
}

#[tokio::test]
async fn dots_namespace_bridge_rejects_disabled_custom_unsupported_control_and_duplicate() {
    let server = Server::start(vec![], false).await;
    let runtime = Runtime::default();
    let mut body = body();
    let request = normalize_responses(body.clone()).unwrap();
    let error = TEST_DESKTOP_TOOLS
        .scope(false, run_json(&runtime, &server, &request))
        .await
        .unwrap_err();
    assert!(error.message.contains("additional_tools"));
    TEST_DESKTOP_TOOLS
        .scope(true, async {
            let original = body.clone();
            body["input"][0]["tools"][0]["tools"][0] =
                json!({"type":"custom","name":"patch","format":{"type":"grammar"}});
            let error = run_json(&runtime, &server, &normalize_responses(body).unwrap())
                .await
                .unwrap_err();
            assert!(error.message.contains("custom"));
            let mut body = original.clone();
            body["include"] = json!(["file_search_call.results"]);
            let error = run_json(&runtime, &server, &normalize_responses(body).unwrap())
                .await
                .unwrap_err();
            assert!(error.message.contains("`include`"));
            let mut body = original;
            body["input"][0]["tools"][1]["name"] = json!("alpha");
            let error = run_json(&runtime, &server, &normalize_responses(body).unwrap())
                .await
                .unwrap_err();
            assert!(error.message.contains("Duplicate"));
        })
        .await;
    assert!(server.seen().is_empty());
}

#[tokio::test]
async fn dots_custom_tool_restores_source_and_rejects_wrong_result_family_without_consuming_head() {
    let mut event = call_at(1, "raw-tool");
    let source = "  你好\r\n";
    event["result"]["serverRequest"]["itemToolCall"]["params"]["arguments"] =
        json!({"input":source});
    let server = Server::start(vec![vec![event], vec![delta("success"), done()]], false).await;
    let runtime = Runtime::default();
    let mut body = body();
    body["input"][0]["tools"][1]["tools"][0] =
        json!({"type":"custom","name":"lookup","format":{"type":"text"}});
    body["stream"] = json!(true);
    let (frames, error) = stream(
        &runtime,
        &server,
        &normalize_responses(body.clone()).unwrap(),
    )
    .await;
    assert!(error.is_none(), "{error:?}");
    let output_items = frames.last().unwrap()["response"]["output"]
        .as_array()
        .unwrap();
    let call = &output_items[0];
    assert_eq!(call["type"], "custom_tool_call");
    assert_eq!(call["namespace"], "beta");
    assert_eq!(call["name"], "lookup");
    assert_eq!(call["input"], source);
    assert!(call.get("arguments").is_none());
    assert!(frames.iter().any(|frame| {
        frame["type"] == "response.custom_tool_call_input.delta" && frame["delta"] == source
    }));
    assert!(frames.iter().any(|frame| {
        frame["type"] == "response.custom_tool_call_input.done" && frame["input"] == source
    }));
    body["stream"] = json!(false);
    let history = body["input"].as_array_mut().unwrap();
    history.extend(output_items.iter().cloned());
    history.push(output(call));
    let error = run_json(
        &runtime,
        &server,
        &normalize_responses(body.clone()).unwrap(),
    )
    .await
    .unwrap_err();
    assert_eq!(error.code.as_deref(), Some("dots_tool_results_mismatch"));
    assert_eq!(error.http_status, Some(409));
    assert_eq!(server.seen().len(), 3);
    body["input"][3]["type"] = json!("custom_tool_call_output");
    let final_answer = run_json(&runtime, &server, &normalize_responses(body).unwrap())
        .await
        .unwrap();
    assert_eq!(final_answer["output"][0]["content"][0]["text"], "success");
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

async fn stream(
    runtime: &Runtime,
    server: &Server,
    request: &CanonicalRelayRequest,
) -> (Vec<Value>, Option<String>) {
    use crate::upstream::response_types::UpstreamStreamingResponse;

    let response = with_caller(runtime.execute_stream_at(
        &rquest::Client::builder().no_proxy().build().unwrap(),
        std::time::Duration::from_secs(3),
        "account-a",
        &payload(),
        request,
        "fixture-model",
        &server.url,
    ))
    .await
    .unwrap();
    let UpstreamStreamingResponse::NativeEvents(mut stream) = response.split_native_usage().0
    else {
        panic!("expected native Responses SSE");
    };
    let mut frames = Vec::new();
    while let Some(frame) = stream.next().await {
        let bytes = match frame {
            Ok(frame) => frame,
            Err(error) => return (frames, Some(format!("{error:?}"))),
        };
        let text = std::str::from_utf8(&bytes).unwrap();
        let data = text
            .lines()
            .find_map(|line| line.strip_prefix("data: "))
            .unwrap();
        frames.push(serde_json::from_str(data).unwrap());
    }
    (frames, None)
}
