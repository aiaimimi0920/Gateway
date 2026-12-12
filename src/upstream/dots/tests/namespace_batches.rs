//! Cross-declaration identities and atomic tool batches use the real loopback transport.
use super::{
    fixture::Server,
    namespace_bridge::{body, call_at},
    reasoning_replay::reply,
    *,
};
use crate::protocol::responses::normalize_responses;

fn mixed_body() -> Value {
    let mut body = body();
    let top = body["input"][0]["tools"].as_array_mut().unwrap().remove(0);
    body["tools"] = json!([top]);
    body["parallel_tool_calls"] = json!(true);
    body
}

#[tokio::test]
async fn dots_namespace_object_arguments_replay_keeps_exact_call_identity() {
    for stream in [false, true] {
        let server = Server::start(
            vec![vec![call_at(1, "beta")], vec![delta("complete"), done()]],
            false,
        )
        .await;
        let runtime = Runtime::default();
        let mut body = mixed_body();
        let first = reply(&runtime, &server, body.clone(), stream).await;
        let call = &first["output"][0];
        assert_eq!(call["namespace"], "beta");
        let mut object_call = call.clone();
        object_call["arguments"] =
            serde_json::from_str(call["arguments"].as_str().unwrap()).unwrap();
        body["input"].as_array_mut().unwrap().extend([
            object_call,
            json!({"type":"function_call_output","call_id":call["call_id"],"output":"result"}),
        ]);
        let mut changed = body.clone();
        changed["input"][2]["arguments"]["path"] = json!("different.txt");
        let error = run_json(&runtime, &server, &normalize_responses(changed).unwrap())
            .await
            .unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_history_mismatch"));
        assert_eq!(server.seen().len(), 3);
        let answer = reply(&runtime, &server, body, !stream).await;
        assert_eq!(answer["output"][0]["content"][0]["text"], "complete");
        assert_eq!(server.seen()[4].1["request"]["requestId"], "beta");
        assert_eq!(
            server.methods().iter().filter(|m| *m == "Prewarm").count(),
            1
        );
    }
}

#[tokio::test]
async fn dots_namespace_batch_rejects_partial_duplicate_then_accepts_reversed_mixed_results() {
    for stream in [false, true] {
        let server = Server::start(
            vec![
                vec![call_at(0, "alpha"), call_at(1, "beta")],
                vec![],
                vec![delta("done"), done()],
            ],
            false,
        )
        .await;
        let runtime = Runtime::default();
        let mut body = mixed_body();
        let first = reply(&runtime, &server, body.clone(), stream).await;
        let calls = first["output"].as_array().unwrap();
        assert_eq!(calls.len(), 2);
        let alpha = calls
            .iter()
            .find(|call| call["namespace"] == "alpha")
            .unwrap();
        let beta = calls
            .iter()
            .find(|call| call["namespace"] == "beta")
            .unwrap();
        assert_eq!(alpha["name"], beta["name"]);
        let beta_result = json!({"type":"function_call_output","call_id":beta["call_id"],
            "output":"beta failed","is_error":true});
        let alpha_result = json!({"type":"function_call_output","call_id":alpha["call_id"],
            "output":"alpha succeeded"});
        body["input"]
            .as_array_mut()
            .unwrap()
            .extend(calls.iter().cloned());
        for (results, expected) in [
            (vec![beta_result.clone()], "dots_tool_results_mismatch"),
            (
                vec![beta_result.clone(), beta_result.clone()],
                "dots_unsupported_request",
            ),
        ] {
            let mut bad = body.clone();
            bad["input"].as_array_mut().unwrap().extend(results);
            let error = run_json(&runtime, &server, &normalize_responses(bad).unwrap())
                .await
                .unwrap_err();
            assert_eq!(error.code.as_deref(), Some(expected));
            assert_eq!(server.seen().len(), 3);
        }
        body["input"]
            .as_array_mut()
            .unwrap()
            .extend([beta_result, alpha_result]);
        let final_answer = reply(&runtime, &server, body, !stream).await;
        assert_eq!(final_answer["output"][0]["content"][0]["text"], "done");
        let seen = server.seen();
        let replies: Vec<_> = seen
            .iter()
            .filter(|(_, req)| {
                req["method"]
                    .as_str()
                    .unwrap()
                    .ends_with("/RespondServerRequest")
            })
            .map(|(_, req)| &req["request"])
            .collect();
        assert_eq!(replies.len(), 2);
        for (id, success, text) in [
            ("alpha", true, "alpha succeeded"),
            ("beta", false, "beta failed"),
        ] {
            let response = replies.iter().find(|req| req["requestId"] == id).unwrap();
            assert_eq!(
                response["result"]["dynamicToolCallResponse"]["success"],
                success
            );
            assert!(response.to_string().contains(text));
        }
        assert_eq!(
            server.methods().iter().filter(|m| *m == "Prewarm").count(),
            1
        );
    }
}

#[tokio::test]
async fn dots_namespace_redeclaration_across_top_and_inline_is_zero_send() {
    let server = Server::start(vec![], false).await;
    let mut body = mixed_body();
    body["input"][0]["tools"][0]["name"] = json!("alpha");
    let error = run_json(
        &Runtime::default(),
        &server,
        &normalize_responses(body).unwrap(),
    )
    .await
    .unwrap_err();
    assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
    assert!(error.message.contains("Duplicate"));
    assert!(server.seen().is_empty());
}

#[tokio::test]
async fn dots_namespace_invalid_argument_shapes_remain_zero_send() {
    let server = Server::start(vec![], false).await;
    for (kind, field, value) in [
        ("function_call", "arguments", json!([])),
        ("function_call", "arguments", json!(false)),
        ("function_call", "arguments", Value::Null),
        ("custom_tool_call", "input", json!({"input":"opaque"})),
    ] {
        let mut body = mixed_body();
        body["input"].as_array_mut().unwrap().push(json!({
            "type":kind,"name":"lookup","namespace":"beta","call_id":"foreign",field:value
        }));
        body["input"]
            .as_array_mut()
            .unwrap()
            .push(json!({"role":"user","content":"continue"}));
        let error = run_json(
            &Runtime::default(),
            &server,
            &normalize_responses(body).unwrap(),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
        let detail = if kind == "custom_tool_call" {
            "Dots cannot replay custom or shell tool entries in `input`."
        } else {
            "Invalid or unsupported `input` entry."
        };
        assert!(error.message.contains(detail));
    }
    assert!(server.seen().is_empty());
}
