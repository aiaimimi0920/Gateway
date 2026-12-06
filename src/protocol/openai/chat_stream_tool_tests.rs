//! Tool completion must carry actual identity, even when its fragments arrive separately.
use super::*;
fn accept(
    state: &mut Admission,
    delta: Value,
    finish: Value,
) -> Result<(Option<Bytes>, Option<Bytes>), ProtocolStreamError> {
    state.accept(SseFrame {
        event_name: None,
        data: json!({"choices":[{"index":0,"delta":delta,"finish_reason":finish}]}).to_string(),
    })
}
#[test]
fn incomplete_tool_identity_is_not_replaced_by_converter_defaults() {
    for reason in ["tool_calls", "stop", "length", "content_filter"] {
        for call in [
            json!({"index":0}),
            json!({"index":0,"id":"call","function":{"arguments":"{}"}}),
            json!({"index":0,"function":{"name":"lookup","arguments":"{}"}}),
            json!({"index":0,"id":"call","function":{"name":"lookup"}}),
        ] {
            assert!(accept(
                &mut Admission::default(),
                json!({"tool_calls":[call]}),
                json!(reason)
            )
            .is_err());
        }
    }
    assert!(accept(
        &mut Admission::default(),
        json!({"function_call":{"arguments":"{}"}}),
        json!("function_call")
    )
    .is_err());
}
#[test]
fn interleaved_tool_argument_fragments_are_emitted_before_completion() {
    let mut state = Admission::default();
    accept(
        &mut state,
        json!({"tool_calls":[{"index":0,"id":"call0"},{"index":1,"id":"call1"}]}),
        Value::Null,
    )
    .unwrap();
    accept(
        &mut state,
        json!({"tool_calls":[{"index":1,"function":{"name":"second"}},{"index":0,"function":{"name":"first"}}]}),
        Value::Null,
    )
    .unwrap();
    let calls = json!([
        {"index":1,"function":{"arguments":"{\"second\":"}},
        {"index":0,"function":{"arguments":"{\"first\":"}}
    ]);
    let (live, held) = accept(&mut state, json!({"tool_calls":calls}), Value::Null).unwrap();
    assert!(held.is_none());
    assert_eq!(
        parse_frame(live.unwrap())["choices"],
        json!([{"index":0,"delta":{"tool_calls":calls},"finish_reason":null}])
    );
    assert!(!state.complete());

    let calls = json!([
        {"index":0,"function":{"arguments":"1}"}},
        {"index":1,"function":{"arguments":"2}"}}
    ]);
    let (live, held) =
        accept(&mut state, json!({"tool_calls":calls}), json!("tool_calls")).unwrap();
    assert_eq!(
        parse_frame(live.unwrap())["choices"],
        json!([{"index":0,"delta":{"tool_calls":calls},"finish_reason":null}])
    );
    assert_eq!(
        parse_frame(held.unwrap())["choices"],
        json!([{"index":0,"delta":{},"finish_reason":"tool_calls"}])
    );
    let (live, terminal) = state
        .accept(SseFrame {
            event_name: None,
            data: "[DONE]".into(),
        })
        .unwrap();
    assert!(live.is_none());
    assert_eq!(terminal.unwrap().as_ref(), b"data: [DONE]\n\n");
    assert!(state.complete());
}

fn parse_frame(frame: Bytes) -> Value {
    let frame = std::str::from_utf8(&frame).unwrap();
    serde_json::from_str(frame.strip_prefix("data: ").unwrap()).unwrap()
}
