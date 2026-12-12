use super::{fixture::Server, *};
use crate::protocol::responses::normalize_responses;

fn bad_tool(id: &str) -> Value {
    let mut event = tool(id);
    event["result"]["serverRequest"]["itemToolCall"]["params"]["arguments"] = json!("bad json");
    event
}

fn response_calls(server: &Server) -> Vec<Value> {
    server
        .seen()
        .into_iter()
        .map(|(_, body)| body)
        .filter(|body| {
            body["method"]
                .as_str()
                .unwrap()
                .ends_with("/RespondServerRequest")
        })
        .map(|body| body["request"].clone())
        .collect()
}

#[tokio::test]
async fn dots_client_tool_error_resumes_original_turn_with_false_and_keeps_text() {
    let server = Server::start(
        vec![
            vec![tool("server-original")],
            vec![delta("fallback answer"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let req = request(true);
    let first = run_json(&runtime, &server, &req).await.unwrap();
    let mut body = req.raw_body;
    body["previous_response_id"] = first["id"].clone();
    body["input"] = json!([{
        "type":"function_call_output",
        "call_id":first["output"][0]["call_id"],
        "status":"incomplete",
        "output":"fixture tool failed",
    }]);
    let req = normalize_responses(body).unwrap();
    let answer = run_json(&runtime, &server, &req).await.unwrap();
    assert_eq!(answer["status"], "completed");
    assert_eq!(answer["output"][0]["content"][0]["text"], "fallback answer");
    assert_eq!(
        response_calls(&server),
        vec![
            json!({"threadId":"thread-fixture","requestId":"server-original","result":{
                "dynamicToolCallResponse":{"success":false,"contentItems":{"values":[
                    {"inputText":{"text":"fixture tool failed"}}
                ]}}}
            })
        ]
    );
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

#[tokio::test]
async fn dots_malformed_known_call_is_rejected_once_then_valid_call_and_result_complete() {
    let server = Server::start(
        vec![
            vec![bad_tool("bad")],
            vec![bad_tool("bad"), tool("valid")],
            vec![delta("recovered"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let first = run_json(&runtime, &server, &request(true)).await.unwrap();
    let output = first["output"].as_array().unwrap();
    assert_eq!(output.len(), 1);
    assert_eq!(output[0]["name"], "read_file");
    let mut body = request(true).raw_body;
    body["input"] =
        json!([{"type":"function_call_output","call_id":output[0]["call_id"],"output":"ok"}]);
    let answer = run_json(&runtime, &server, &normalize_responses(body).unwrap())
        .await
        .unwrap();
    assert_eq!(answer["output"][0]["content"][0]["text"], "recovered");
    let replies = response_calls(&server);
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["requestId"], "bad");
    assert_eq!(
        replies[0]["result"]["dynamicToolCallResponse"]["success"],
        false
    );
    assert_eq!(replies[1]["requestId"], "valid");
    assert_eq!(
        replies[1]["result"]["dynamicToolCallResponse"]["success"],
        true
    );
}

#[tokio::test]
async fn dots_tool_recovery_is_bounded_and_does_not_answer_uncorrelated_or_unknown_calls() {
    let mut no_turn = bad_tool("unbound");
    no_turn["result"]["serverRequest"]["itemToolCall"]["params"]
        .as_object_mut()
        .unwrap()
        .remove("turnId");
    let mut unknown = bad_tool("unknown");
    unknown["result"]["serverRequest"]["itemToolCall"]["params"]["tool"] = json!("unregistered");
    for (rounds, count, code) in [
        (vec![vec![no_turn]], 0, "dots_tool_invalid"),
        (vec![vec![unknown]], 0, "dots_tool_unknown"),
        (
            ["bad1", "bad2", "bad3", "bad4"]
                .into_iter()
                .map(|id| vec![bad_tool(id)])
                .collect(),
            3,
            "dots_tool_recovery_limit",
        ),
    ] {
        let server = Server::start(rounds, false).await;
        let err = run_json(&Runtime::default(), &server, &request(true))
            .await
            .unwrap_err();
        assert_eq!(err.code.as_deref(), Some(code));
        assert_eq!(response_calls(&server).len(), count);
        server.wait_for("InterruptTurn").await;
    }
}

#[tokio::test]
async fn dots_required_tool_has_terminal_guard_and_allows_completion_after_failed_result() {
    let runtime = Runtime::default();
    let mut body = request(true).raw_body;
    body["tool_choice"] = json!("required");
    let req = normalize_responses(body.clone()).unwrap();

    let skip = Server::start(vec![vec![delta("plain answer"), done()]], false).await;
    let err = run_json(&runtime, &skip, &req).await.unwrap_err();
    assert_eq!(err.code.as_deref(), Some("dots_required_tool_not_called"));
    assert_eq!(skip.methods(), ["Prewarm", "Attach", "AddUserMessage"]);

    let server = Server::start(
        vec![vec![tool("required")], vec![delta("fallback"), done()]],
        false,
    )
    .await;
    let first = run_json(&runtime, &server, &req).await.unwrap();
    body["previous_response_id"] = first["id"].clone();
    body["input"] = json!([{
        "type":"function_call_output","call_id":first["output"][0]["call_id"],"is_error":true
    }]);
    let combined = run_json(&runtime, &server, &normalize_responses(body).unwrap())
        .await
        .unwrap();
    assert_eq!(combined["output"][0]["content"][0]["text"], "fallback");
    assert_eq!(
        response_calls(&server)[0]["result"]["dynamicToolCallResponse"]["success"],
        false
    );
}

#[tokio::test]
async fn dots_empty_failed_results_send_fixed_explanation_to_original_turn() {
    for output in [
        json!(""),
        json!([]),
        json!([{"type":"input_text","text":""}]),
    ] {
        let server = Server::start(
            vec![vec![tool("empty")], vec![delta("fallback"), done()]],
            false,
        )
        .await;
        let runtime = Runtime::default();
        let mut body = request(true).raw_body;
        let first = run_json(
            &runtime,
            &server,
            &normalize_responses(body.clone()).unwrap(),
        )
        .await
        .unwrap();
        body["previous_response_id"] = first["id"].clone();
        body["input"] = json!([{
            "type":"function_call_output","call_id":first["output"][0]["call_id"],
            "is_error":true,"output":output
        }]);
        let final_response = run_json(&runtime, &server, &normalize_responses(body).unwrap())
            .await
            .unwrap();
        assert_eq!(
            final_response["output"][0]["content"][0]["text"],
            "fallback"
        );
        let replies = response_calls(&server);
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0]["threadId"], "thread-fixture");
        assert_eq!(
            replies[0]["result"]["dynamicToolCallResponse"],
            json!({
                "success":false,"contentItems":{"values":[{"inputText":{
                    "text":"The client reported tool failure without output."
                }}]}
            })
        );
        assert_eq!(
            server
                .methods()
                .iter()
                .filter(|name| *name == "AddUserMessage")
                .count(),
            1
        );
    }
}
