use super::*;
use crate::protocol::canonical::TokenUsage;

fn projection(responses: bool, include_usage: Option<bool>) -> Projection {
    let mut request = super::super::tests::request(false);
    request.endpoint_kind = if responses {
        EndpointKind::Responses
    } else {
        EndpointKind::ChatCompletions
    };
    request.stream = true;
    if let Some(include) = include_usage {
        request.raw_body["stream_options"] = json!({"include_usage":include});
    }
    Projection::new(&request, "resp_dots_fixture".into(), "fixture-model".into())
}

fn answer(text: &str, calls: Vec<CanonicalToolCall>) -> CanonicalRelayResponse {
    CanonicalRelayResponse {
        bedrock_turn: None,
        vertex_turn: None,
        model_declaration: None,
        model: "fixture-model".into(),
        text: text.into(),
        sources: Vec::new(),
        usage: None,
        finish_reason: Some(
            if calls.is_empty() {
                "stop"
            } else {
                "tool_calls"
            }
            .into(),
        ),
        tool_calls: calls,
        upstream_status: Some(200),
    }
}

fn tool() -> CanonicalToolCall {
    CanonicalToolCall {
        id: Some("call_fixture".into()),
        call_type: "function".into(),
        name: Some("read_file".into()),
        arguments: Some(r#"{"path":"fixture.rs"}"#.into()),
        raw: HashMap::new(),
    }
}

fn drain(projection: &mut Projection) -> Vec<Value> {
    let mut values = Vec::new();
    while let Some(frame) = projection.take_frame() {
        let frame = std::str::from_utf8(&frame).unwrap();
        let data = frame
            .lines()
            .find_map(|line| line.strip_prefix("data: "))
            .unwrap();
        if data != "[DONE]" {
            values.push(serde_json::from_str(data).unwrap());
        }
    }
    assert_eq!(projection.frame_bytes, 0);
    values
}

#[test]
fn responses_keep_item_order_identity_summary_and_terminal_consistent() {
    let mut output = projection(true, None);
    output
        .observe(Delta::Summary {
            item_id: "reasoning-a".into(),
            index: 0,
            text: "摘要".into(),
        })
        .unwrap();
    output.observe(Delta::Text("你好".into())).unwrap();
    output.observe(Delta::Tool(tool())).unwrap();
    output
        .observe(Delta::Summary {
            item_id: "reasoning-a".into(),
            index: 0,
            text: "续".into(),
        })
        .unwrap();
    output
        .observe(Delta::Summary {
            item_id: "reasoning-b".into(),
            index: 0,
            text: "另一摘要".into(),
        })
        .unwrap();
    let mut frames = drain(&mut output);
    assert!(frames
        .iter()
        .all(|frame| frame["type"] != "response.completed"));
    let completed = output.complete(&answer("你好", vec![tool()])).unwrap();
    frames.extend(drain(&mut output));
    assert_eq!(completed["id"], "resp_dots_fixture");
    assert_eq!(completed["output"][0]["summary"][0]["text"], "摘要续");
    assert_eq!(completed["output"][1]["content"][0]["text"], "你好");
    assert_eq!(completed["output"][2]["call_id"], "call_fixture");
    assert_eq!(completed["output"][3]["summary"][0]["text"], "另一摘要");
    assert!(completed["usage"].is_null());
    assert_eq!(frames[0]["type"], "response.created");
    assert_eq!(frames[1]["type"], "response.in_progress");
    assert_eq!(frames[0]["response"]["created_at"], completed["created_at"]);
    assert_eq!(frames.last().unwrap()["response"], completed);
    for (sequence, frame) in frames.iter().enumerate() {
        assert_eq!(frame["sequence_number"], sequence);
    }
    let added: Vec<_> = frames
        .iter()
        .filter(|frame| frame["type"] == "response.output_item.added")
        .collect();
    let done: Vec<_> = frames
        .iter()
        .filter(|frame| frame["type"] == "response.output_item.done")
        .collect();
    assert_eq!(added.len(), 4);
    for index in 0..4 {
        assert_eq!(added[index]["output_index"], index);
        assert_eq!(added[index]["item"]["id"], completed["output"][index]["id"]);
        assert_eq!(done[index]["item"], completed["output"][index]);
        assert_eq!(done[index]["item"]["status"], "completed");
    }
    let arguments = frames
        .iter()
        .find(|frame| frame["type"] == "response.function_call_arguments.delta")
        .unwrap();
    assert_eq!(arguments["output_index"], 2);
    assert_eq!(arguments["delta"], tool().arguments.unwrap());
    assert!(output.observe(Delta::Text("late".into())).is_err());
    assert!(output.complete(&answer("你好", vec![tool()])).is_err());
}

#[test]
fn chat_summary_and_full_tool_arguments_are_not_reasoning_content() {
    let mut output = projection(false, None);
    output
        .observe(Delta::Summary {
            item_id: "rs".into(),
            index: 0,
            text: "公开摘要".into(),
        })
        .unwrap();
    output.observe(Delta::Text("答案".into())).unwrap();
    output.observe(Delta::Tool(tool())).unwrap();
    let completed = output.complete(&answer("答案", vec![tool()])).unwrap();
    let frames = drain(&mut output);
    assert_eq!(
        completed["choices"][0]["message"]["reasoning_summary"],
        "公开摘要"
    );
    assert!(completed["choices"][0]["message"]
        .get("reasoning_content")
        .is_none());
    assert_eq!(frames[0]["choices"][0]["delta"]["role"], "assistant");
    assert_eq!(
        frames[1]["choices"][0]["delta"]["reasoning_summary"],
        "公开摘要"
    );
    assert_eq!(
        frames[3]["choices"][0]["delta"]["tool_calls"][0]["function"]["arguments"],
        tool().arguments.unwrap()
    );
    for frame in &frames {
        assert_eq!(frame["id"], completed["id"]);
        assert_eq!(frame["created"], completed["created"]);
        assert!(frame.get("usage").is_none());
    }
    assert!(completed["usage"].is_null());
}

#[test]
fn chat_usage_chunk_is_opt_in_and_unknown_usage_stays_null() {
    for requested in [None, Some(false), Some(true)] {
        for known in [false, true] {
            let mut output = projection(false, requested);
            let mut answer = answer("", vec![]);
            if known {
                answer.usage = Some(TokenUsage {
                    prompt_tokens: 7,
                    completion_tokens: 3,
                    total_tokens: 10,
                    cache_read_input_tokens: Some(2),
                    cache_creation_input_tokens: None,
                });
            }
            let completed = output.complete(&answer).unwrap();
            let frames = drain(&mut output);
            let chunks: Vec<_> = frames
                .iter()
                .filter(|frame| frame["choices"] == json!([]))
                .collect();
            assert_eq!(chunks.len(), usize::from(requested == Some(true)));
            if requested == Some(true) {
                assert_eq!(chunks[0]["usage"], completed["usage"]);
            } else {
                assert!(frames.iter().all(|frame| frame.get("usage").is_none()));
            }
            assert_eq!(completed["usage"].is_null(), !known);
        }
    }
}

#[test]
fn responses_usage_uses_native_names_only_when_observed() {
    let mut output = projection(true, None);
    let mut answer = answer("", vec![]);
    answer.usage = Some(TokenUsage {
        prompt_tokens: 8,
        completion_tokens: 4,
        total_tokens: 12,
        cache_read_input_tokens: Some(1),
        cache_creation_input_tokens: None,
    });
    let completed = output.complete(&answer).unwrap();
    assert_eq!(completed["usage"]["input_tokens"], 8);
    assert_eq!(completed["usage"]["output_tokens"], 4);
    assert_eq!(
        completed["usage"]["input_tokens_details"]["cached_tokens"],
        1
    );
    assert!(completed["usage"].get("prompt_tokens").is_none());
}

#[test]
fn missing_delta_or_terminal_never_fabricates_completed_output() {
    let mut output = projection(true, None);
    assert!(output.complete(&answer("missing delta", vec![])).is_err());
    let mut missing_terminal = answer("", vec![]);
    missing_terminal.finish_reason = None;
    assert!(output.complete(&missing_terminal).is_err());
    assert!(drain(&mut output)
        .iter()
        .all(|frame| frame["type"] != "response.completed"));
}

#[test]
fn summary_indices_tool_ids_and_output_memory_are_bounded() {
    let mut gap = projection(true, None);
    assert!(gap
        .observe(Delta::Summary {
            item_id: "rs".into(),
            index: 64,
            text: "gap".into()
        })
        .is_err());
    let mut tools = projection(true, None);
    tools.observe(Delta::Tool(tool())).unwrap();
    assert!(tools.observe(Delta::Tool(tool())).is_err());
    let mut limited = projection(true, None);
    limited.data_bytes = MAX_BYTES - 2;
    assert!(limited.observe(Delta::Text("too large".into())).is_err());
    let mut queue = projection(false, None);
    queue.frame_bytes = MAX_BYTES;
    assert!(queue.observe(Delta::Text("full queue".into())).is_err());
}

#[test]
fn native_summary_indices_map_to_stable_contiguous_public_indices() {
    let mut output = projection(true, None);
    for (index, text) in [(7, "first"), (3, "second"), (7, " continued")] {
        output
            .observe(Delta::Summary {
                item_id: "rs".into(),
                index,
                text: text.into(),
            })
            .unwrap();
    }
    let completed = output.complete(&answer("", vec![])).unwrap();
    assert_eq!(
        completed["output"][0]["summary"],
        json!([
            {"type":"summary_text","text":"first continued"},
            {"type":"summary_text","text":"second"}
        ])
    );
    let frames = drain(&mut output);
    let indices: Vec<_> = frames
        .iter()
        .filter(|frame| frame["type"] == "response.reasoning_summary_text.delta")
        .map(|frame| frame["summary_index"].as_u64().unwrap())
        .collect();
    assert_eq!(indices, [0, 1, 0]);
}
