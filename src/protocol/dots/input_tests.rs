use super::request::prepare;
use crate::protocol::{openai, responses};
use serde_json::{json, Value};

fn response(input: Value) -> crate::protocol::canonical::CanonicalRelayRequest {
    responses::normalize_responses(json!({"model":"fixture","input":input})).unwrap()
}

#[test]
fn dots_responses_rejects_fields_owned_by_chat_completions() {
    for (field, value) in [
        ("messages", json!([{"role":"system","content":"不得忽略"}])),
        ("reasoning_effort", json!("high")),
        ("stream_options", json!({"include_usage":true})),
    ] {
        let mut raw = json!({"model":"fixture","input":"hi"});
        raw[field] = value;
        assert!(prepare(&responses::normalize_responses(raw).unwrap(), "fixture").is_err());
    }
}

#[test]
fn dots_responses_accepts_terminal_function_outputs_and_rejects_nonterminal_or_other_types() {
    let output = json!({"type":"function_call_output","call_id":"call_same","output":"done"});
    assert!(prepare(&response(json!([output.clone()])), "fixture").is_ok());
    for kind in ["local_shell_call_output", "reasoning"] {
        let mut other = output.clone();
        other["type"] = json!(kind);
        other["id"] = json!("call_same");
        assert!(
            prepare(&response(json!([other])), "fixture").is_err(),
            "{kind}"
        );
    }
    for (status, success) in [
        ("completed", true),
        ("failed", false),
        ("incomplete", false),
    ] {
        let mut other = output.clone();
        other["status"] = json!(status);
        let prepared = prepare(&response(json!([other])), "fixture").unwrap();
        assert_eq!(prepared.tool_results[0].success, success, "{status}");
    }
    let mut other = output;
    other["status"] = json!("in_progress");
    assert!(prepare(&response(json!([other])), "fixture").is_err());
}

#[test]
fn dots_propagates_explicit_tool_failure_and_never_guesses_from_text() {
    for (output, failed, success) in [
        (json!("error"), None, true),
        (json!([]), None, true),
        (json!("failed detail"), Some(true), false),
        (json!(null), Some(true), false),
    ] {
        let mut item = json!({"role":"tool","tool_call_id":"call_fixture","content":output});
        if let Some(flag) = failed {
            item["is_error"] = json!(flag);
        }
        let req = openai::normalize_chat_completions(json!({"model":"fixture","messages":[item]}))
            .unwrap();
        let prepared = prepare(&req, "fixture").unwrap();
        assert_eq!(prepared.tool_results[0].success, success);
        assert_eq!(
            prepared.history[0].get("dots_tool_failed").is_some(),
            !success
        );
        assert_eq!(
            prepared.tool_results[0].content_items.is_empty(),
            output.is_array()
        );
    }

    let req = response(json!([{
        "type":"custom_tool_call_output","call_id":"call_fixture",
        "is_error":true,"output":"custom failure"
    }]));
    let prepared = prepare(&req, "fixture").unwrap();
    assert!(prepared.tool_results[0].custom);
    assert!(!prepared.tool_results[0].success);
    assert_eq!(
        prepared.tool_results[0].content_items[0]["inputText"]["text"],
        "custom failure"
    );

    let req = response(json!([{
        "type":"function_call_output","call_id":"call_fixture","is_error":"yes","output":"bad marker"
    }]));
    assert!(prepare(&req, "fixture").is_err());
}

#[test]
fn dots_empty_failed_tool_output_gets_explanation_without_rewriting_history() {
    const EXPLANATION: &str = "The client reported tool failure without output.";
    for responses in [false, true] {
        let text_kind = if responses { "input_text" } else { "text" };
        for output in [
            Value::Null,
            json!([]),
            json!(""),
            json!([{"type":text_kind,"text":""}]),
            json!([{"type":text_kind,"text":""},{"type":text_kind,"text":""}]),
            json!("precise error"),
        ] {
            for failed in [false, true] {
                if output.is_null() && !failed {
                    continue;
                }
                let req = if responses {
                    response(
                        json!([{"type":"function_call_output","call_id":"call_fixture",
                        "output":output,"is_error":failed}]),
                    )
                } else {
                    openai::normalize_chat_completions(json!({"model":"fixture","messages":[{
                        "role":"tool","tool_call_id":"call_fixture","content":output,"is_error":failed
                    }]})).unwrap()
                };
                let prepared = prepare(&req, "fixture").unwrap();
                let mut original = serde_json::to_value(&req.messages[0]).unwrap();
                if failed {
                    original["dots_tool_failed"] = json!(true);
                }
                assert_eq!(prepared.history, [original]);
                let result = &prepared.tool_results[0];
                assert_eq!(result.success, !failed);
                if failed && output != "precise error" {
                    assert_eq!(
                        result.content_items,
                        [json!({"inputText":{"text":EXPLANATION}})]
                    );
                } else {
                    assert!(!serde_json::to_string(&result.content_items)
                        .unwrap()
                        .contains(EXPLANATION));
                    if output == "precise error" {
                        assert_eq!(
                            result.content_items,
                            [json!({"inputText":{"text":"precise error"}})]
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn dots_rejects_raw_content_or_history_that_normalization_would_discard() {
    for input in [
        json!([{"type":"reasoning","summary":[]},{"role":"user","content":"hi"}]),
        json!([{"role":"user","content":[{"type":"input_text"}]}]),
        json!([{"role":"user","content":[{"type":"input_text","text":"hi","cache_control":{"type":"ephemeral"}}]}]),
        json!([{"type":"custom_tool_call","call_id":"call_same","name":"read","input":42},{"role":"user","content":"hi"}]),
        json!([{"type":"message","role":"user","content":"hi","phase":"analysis"}]),
    ] {
        assert!(prepare(&response(input), "fixture").is_err());
    }
    for message in [
        json!({"role":"assistant","content":null,"refusal":"No"}),
        json!({"role":"assistant","content":null,"tool_calls":[{"id":"call","type":"custom","custom":{"name":"x","input":"y"}}]}),
        json!({"role":"user","content":"hi","audio":{"id":"a"}}),
    ] {
        let req = openai::normalize_chat_completions(
            json!({"model":"fixture","messages":[message,{"role":"user","content":"continue"}]}),
        )
        .unwrap();
        assert!(prepare(&req, "fixture").is_err());
    }
}

#[test]
fn dots_responses_text_history_and_function_output_arrays_are_supported() {
    let req = response(json!([
        {"type":"message","role":"assistant","id":"msg_previous","status":"completed","content":[{"type":"output_text","text":"hello","annotations":[]}]},
        {"role":"user","content":[{"type":"input_text","text":"continue"}]}
    ]));
    assert!(prepare(&req, "fixture").is_ok());
    let prepared = prepare(
        &response(json!([{
            "type":"function_call_output","call_id":"call_same","status":"completed",
            "output":[{"type":"input_text","text":"done"}]
        }])),
        "fixture",
    )
    .unwrap();
    assert_eq!(
        prepared.tool_results[0].content_items,
        vec![json!({"inputText":{"text":"done"}})]
    );
}

fn goal_objective() -> Value {
    json!({
        "type":"function_call_output", "id":"fco_00000000-0000-4000-8000-000000000001",
        "name":"goal_objective", "namespace":"agent", "output":"Geography only"
    })
}

#[test]
fn dots_codex_goal_objective_preserves_context_without_filling_a_tool_call() {
    let mut body = responses::desktop_tools_fixture("fixture", true);
    let items = body["input"].as_array_mut().unwrap();
    items.insert(2, goal_objective());
    let req = responses::normalize_responses(body.clone()).unwrap();
    assert_eq!(req.raw_body, body);
    let prepared = prepare(&req, "fixture").unwrap();
    assert!(prepared.tool_results.is_empty());
    assert_eq!(prepared.history[0]["role"], "user");
    assert_eq!(
        prepared.history[0]["content"][0]["text"],
        "[goal_objective]\nGeography only"
    );
    assert!(prepared.add_message["input"]["values"][0]["text"]["text"]
        .as_str()
        .unwrap()
        .contains("Geography only"));
    assert!(!prepared.prewarm.to_string().contains("Geography only"));
}

#[test]
fn dots_codex_goal_objective_never_links_to_an_adjacent_call_of_the_same_name() {
    let req = response(json!([
        {"type":"function_call", "name":"goal_objective", "call_id":"call_same", "arguments":"{}"},
        goal_objective(),
        {"role":"user", "content":"continue"}
    ]));
    let prepared = prepare(&req, "fixture").unwrap();
    assert!(prepared.tool_results.is_empty());
    assert_eq!(prepared.history[0]["tool_calls"][0]["id"], "call_same");
    assert_eq!(prepared.history[1]["role"], "user");
    assert!(prepared.history[1]["tool_call_id"].is_null());
}

#[test]
fn dots_codex_goal_objective_exception_does_not_admit_other_output_shapes() {
    for (key, value) in [
        ("namespace", json!("other")),
        ("name", json!("other")),
        ("id", json!("call_dots_now")),
        ("output", json!([{"type":"input_text","text":"goal"}])),
        ("call_id", json!("call_dots_now")),
        ("extra", json!(true)),
    ] {
        let mut goal = goal_objective();
        goal[key] = value;
        assert!(
            prepare(
                &response(json!([goal, {"role":"user","content":"hi"}])),
                "fixture"
            )
            .is_err(),
            "{key}"
        );
    }
}

#[test]
fn dots_codex_delegation_is_user_context_not_a_tool_reply_or_instruction() {
    let mut raw = responses::desktop_tools_fixture("fixture", true);
    let note = responses::delegation_fixture();
    raw["input"].as_array_mut().unwrap().extend([
        json!({"type":"function_call","namespace":"codex_app","name":"send_message_to_thread",
            "call_id":"call_same","arguments":"{}"}),
        note.clone(),
    ]);
    let req = responses::normalize_responses(raw.clone()).unwrap();
    assert_eq!(req.raw_body, raw);
    let prepared = prepare(&req, "fixture").unwrap();
    assert!(prepared.tool_results.is_empty());
    assert!(!prepared.prewarm.to_string().contains("codex_delegation"));
    let last = prepared.history.last().unwrap();
    assert_eq!(last["role"], "user");
    assert!(last["tool_call_id"].is_null());
    let text = format!(
        "[send_message_to_thread]\n{}",
        note["output"].as_str().unwrap()
    );
    assert_eq!(last["content"][0]["text"], text);
    assert_eq!(prepared.tail_input["values"][0]["text"]["text"], text);
    let mut wire = raw;
    responses::normalize_outbound_input(&mut wire).unwrap();
    assert_eq!(wire["input"].as_array().unwrap().last().unwrap(), &note);
    super::TEST_DESKTOP_TOOLS.sync_scope(false, || {
        assert!(prepare(&response(json!([note])), "fixture").is_err());
    });
}

#[test]
fn dots_codex_delegation_rejects_unverified_output_shapes() {
    let note = responses::delegation_fixture();
    let output = note["output"].as_str().unwrap();
    for (key, value) in [
        ("namespace", json!("agent")),
        ("name", json!("other")),
        ("id", json!("fco_bad")),
        ("call_id", json!("unrelated")),
        ("extra", json!(true)),
        ("output", json!("plain text")),
        ("output", json!(output.replace("00000000-", "invalid-"))),
        (
            "output",
            json!(output.replace("第一行\n第二行，保留原文。", "  ")),
        ),
        ("output", json!(format!("{output} trailing"))),
        ("output", json!([{"type":"input_text","text":output}])),
    ] {
        let mut bad = note.clone();
        bad[key] = value;
        let req = response(json!([bad, {"role":"user","content":"next"}]));
        assert!(prepare(&req, "fixture").is_err(), "{key}");
    }
}

fn agent_task() -> Value {
    json!({
        "type":"agent_message","id":"amsg_00000000-0000-4000-8000-000000000001",
        "author":"/root/parent","recipient":"/root/parent/paris",
        "content":[
            {"type":"input_text","text":"Message Type: NEW_TASK\nTask name: /root/parent/paris\nSender: /root/parent\nPayload:\n"},
            {"type":"encrypted_content","encrypted_content":"Where is the capital of France?"}
        ]
    })
}

#[test]
fn dots_codex_agent_task_projects_the_payload_without_promoting_or_replaying_history() {
    let standalone = prepare(&response(json!([agent_task()])), "fixture").unwrap();
    assert!(standalone.starts_agent_task);
    let tail = standalone.tail_input["values"][0]["text"]["text"]
        .as_str()
        .unwrap();
    assert!(tail.ends_with("Payload:\nWhere is the capital of France?"));
    assert_eq!(standalone.add_message["input"], standalone.tail_input);
    assert!(!standalone.prewarm.to_string().contains("capital of France"));
    assert!(!standalone.history[0]
        .to_string()
        .contains("encrypted_content"));

    let fork = response(json!([
        {"role":"user","content":"parent history"},
        {"type":"function_call","call_id":"call_parent","name":"spawn_agent","arguments":"{}"},
        {"type":"function_call_output","call_id":"call_parent","output":"child started"},
        {"role":"developer","content":"fork reminder"},
        agent_task()
    ]));
    let prepared = prepare(&fork, "fixture").unwrap();
    assert!(prepared.starts_agent_task);
    assert!(prepared.tool_results.is_empty());
    assert_eq!(prepared.history[3]["role"], "system");
    assert_eq!(prepared.history[4]["role"], "user");
    assert!(!prepared.prewarm.to_string().contains("fork reminder"));
    let input = &prepared.add_message["input"]["values"];
    let context = input[0]["text"]["text"].as_str().unwrap();
    assert!(context.contains("fork reminder"));
    assert!(!context.contains("capital of France"));
    assert_eq!(input[1], prepared.tail_input["values"][0]);
}

#[test]
fn dots_agent_task_rejects_unknown_envelopes_and_explicit_parent_continuation() {
    let req = response(json!([agent_task()]));
    assert!(super::input::validate(&req, false, false).is_err());
    for (pointer, bad) in [
        ("/id", json!("bad")),
        ("/recipient", json!("/root/outside")),
        ("/content/0/text", json!("Message Type: OTHER")),
        ("/content/1/encrypted_content", json!({"not":"text"})),
        (
            "/content/1",
            json!({"type":"input_image","image_url":"https://example.invalid/"}),
        ),
    ] {
        let mut task = agent_task();
        *task.pointer_mut(pointer).unwrap() = bad;
        let err = prepare(&response(json!([task])), "fixture").err().unwrap();
        assert!(err.message.contains("Unsupported Codex agent message"));
    }
    let req = responses::normalize_responses(json!({
        "model":"fixture","input":[agent_task()],"previous_response_id":"resp_dots_parent"
    }))
    .unwrap();
    assert!(prepare(&req, "fixture")
        .err()
        .unwrap()
        .message
        .contains("separate Dots thread"));
}

#[test]
fn dots_chat_explicit_usage_is_admitted_only_for_streaming() {
    for include in [true, false] {
        for stream in [true, false] {
            let req = openai::normalize_chat_completions(json!({
                "model":"fixture","messages":[{"role":"user","content":"hi"}],
                "stream":stream,"stream_options":{"include_usage":include}
            }))
            .unwrap();
            assert_eq!(prepare(&req, "fixture").is_ok(), stream);
        }
    }
}

#[test]
fn dots_raw_continuation_types_and_empty_content_are_rejected_before_preparation() {
    for previous in [
        json!(null),
        json!(42),
        json!({}),
        json!([]),
        json!("resp_dots_"),
        json!("resp_dots_bad id"),
    ] {
        let req = responses::normalize_responses(json!({
            "model":"fixture","input":"hi","previous_response_id":previous
        }))
        .unwrap();
        assert!(prepare(&req, "fixture").is_err());
    }
    for input in [
        json!([{"type":3,"role":"user","content":"hi"}]),
        json!([{"id":{},"role":"user","content":"hi"}]),
        json!([{"role":"user","content":[]}]),
        json!([{"type":"function_call_output","call_id":"call_dots_test","output":null}]),
        json!([{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:image/png;base64,AAAA"}}]}]),
    ] {
        assert!(prepare(&response(input), "fixture").is_err());
    }
    for content in [
        json!(null),
        json!([{"type":"input_image","image_url":"data:image/png;base64,AAAA"}]),
    ] {
        let req = openai::normalize_chat_completions(json!({
            "model":"fixture","messages":[{"role":"user","content":content}]
        }))
        .unwrap();
        assert!(prepare(&req, "fixture").is_err());
    }
    // An explicit empty string still has one text item; null/[] do not.
    assert!(prepare(&response(json!("")), "fixture").is_ok());
}
