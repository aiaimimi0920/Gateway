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
fn dots_responses_only_accepts_completed_function_outputs() {
    let output = json!({"type":"function_call_output","call_id":"call_same","output":"done"});
    assert!(prepare(&response(json!([output.clone()])), "fixture").is_ok());
    for kind in [
        "custom_tool_call_output",
        "local_shell_call_output",
        "reasoning",
    ] {
        let mut other = output.clone();
        other["type"] = json!(kind);
        other["id"] = json!("call_same");
        assert!(
            prepare(&response(json!([other])), "fixture").is_err(),
            "{kind}"
        );
    }
    for status in ["failed", "in_progress", "incomplete"] {
        let mut other = output.clone();
        other["status"] = json!(status);
        assert!(
            prepare(&response(json!([other])), "fixture").is_err(),
            "{status}"
        );
    }
}

#[test]
fn dots_rejects_raw_content_or_history_that_normalization_would_discard() {
    for input in [
        json!([{"type":"reasoning","summary":[]},{"role":"user","content":"hi"}]),
        json!([{"role":"user","content":[{"type":"input_text"}]}]),
        json!([{"role":"user","content":[{"type":"input_text","text":"hi","cache_control":{"type":"ephemeral"}}]}]),
        json!([{"type":"custom_tool_call","call_id":"call_same","name":"read","input":"x"},{"role":"user","content":"hi"}]),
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
        json!([{"type":"function_call_output","call_id":"call_dots_test","output":[]}]),
        json!([{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:image/png;base64,AAAA"}}]}]),
    ] {
        assert!(prepare(&response(input), "fixture").is_err());
    }
    for content in [
        json!(null),
        json!([]),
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
