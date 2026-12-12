use super::*;
use crate::upstream::dots::events::Events;
use std::collections::HashMap;

fn events() -> Events {
    Events::new(
        "thread-fixture".into(),
        "turn-fixture".into(),
        "fixture-model",
        HashMap::from([("gateway_tool_0".into(), "read_file".into())]),
        &json!({}),
    )
    .unwrap()
}

#[test]
fn dots_usage_is_only_upstream_observation_and_item_completion_does_not_duplicate() {
    let mut parser = events();
    parser.accept(delta("hello")).unwrap();
    parser.accept(note("itemCompleted", json!({
        "turnId":"turn-fixture","item":{"agentMessage":{"id":"message-fixture","text":"hello"}}
    }))).unwrap();
    parser.accept(note("threadTokenUsageUpdated", json!({
        "turnId":"turn-fixture","tokenUsage":{"last":{"inputTokens":"10","outputTokens":2,"totalTokens":"12","cachedInputTokens":4}}
    }))).unwrap();
    parser
        .accept(note("threadTokenUsageUpdated", json!({"tokenUsage":{}})))
        .unwrap();
    parser.accept(done()).unwrap();
    let answer = parser.answer();
    assert_eq!(answer.text, "hello");
    assert_eq!(answer.usage.unwrap().total_tokens, 12);
    assert!(answer.model_declaration.is_none());
}

#[test]
fn dots_incomplete_usage_stays_unknown_and_unknown_tools_are_rejected() {
    let mut parser = events();
    parser
        .accept(note(
            "threadTokenUsageUpdated",
            json!({"tokenUsage":{"last":{"inputTokens":10}}}),
        ))
        .unwrap();
    assert!(parser.response.usage.is_none());
    let mut unknown = tool("call-a");
    unknown["result"]["serverRequest"]["itemToolCall"]["params"]["tool"] = json!("exec_command");
    assert!(parser.accept(unknown).is_err());
    assert!(events()
        .accept(json!({"result":{"serverRequest":{"approval":{"id":"r"}}}}))
        .is_err());
}

#[test]
fn dots_conflicting_final_text_and_missing_terminal_status_fail_closed() {
    let mut parser = events();
    parser.accept(delta("hello")).unwrap();
    assert!(parser
        .accept(note(
            "itemCompleted",
            json!({
                "item":{"agentMessage":{"id":"message-fixture","text":"different"}}
            })
        ))
        .is_err());
    assert!(events()
        .accept(note("turnCompleted", json!({"turn":{"id":"turn-fixture"}})))
        .is_err());
}

#[test]
fn dots_event_error_envelopes_preserve_outer_status_after_identity_validation() {
    for event in [
        json!({"code":8,"error":{"message":"fixture backoff"}}),
        json!({"httpStatus":429,"error":{"code":null}}),
        note(
            "error",
            json!({
                "threadId":"thread-fixture","turnId":"turn-fixture","willRetry":false,
                "code":8,"error":{"message":"fixture backoff"}
            }),
        ),
        note(
            "turnCompleted",
            json!({
                "threadId":"thread-fixture","turn":{"id":"turn-fixture",
                    "status":"TURN_STATUS_FAILED","code":8,"error":{"code":"UNKNOWN"}}
            }),
        ),
        note(
            "error",
            json!({
                "threadId":"thread-fixture","turnId":"turn-fixture","willRetry":false,
                "error":{"message":r#"{"code":8,"error":{"code":null}}"#}
            }),
        ),
    ] {
        let error = events().accept(event).unwrap_err();
        assert_eq!(error.http_status, Some(429));
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
    }
}

#[test]
fn dots_retry_notification_is_not_a_terminal_error() {
    let mut parser = events();
    parser
        .accept(note(
            "error",
            json!({
                "willRetry":true,"error":{"code":"UNAVAILABLE","message":"fixture retry"}
            }),
        ))
        .unwrap();
    parser.accept(delta("recovered")).unwrap();
    parser.accept(done()).unwrap();
    assert_eq!(parser.answer().text, "recovered");
}

#[test]
fn dots_namespace_and_cloud_tool_or_media_items_are_rejected() {
    let mut namespaced = tool("call-a");
    namespaced["result"]["serverRequest"]["itemToolCall"]["params"]["namespace"] = json!("cloud");
    assert_eq!(
        events().accept(namespaced).unwrap_err().code.as_deref(),
        Some("dots_tool_namespace")
    );
    for kind in [
        "imageGeneration",
        "commandExecution",
        "webSearch",
        "unknown",
    ] {
        for event in ["itemStarted", "itemCompleted"] {
            assert_eq!(
                events()
                    .accept(note(event, json!({"item":{kind:{"id":"cloud"}}})))
                    .unwrap_err()
                    .code
                    .as_deref(),
                Some("dots_item_unsupported")
            );
        }
    }
}

#[test]
fn dots_reattach_deduplicates_old_text_tools_and_does_not_invent_turn_usage() {
    let mut parser = events();
    let usage = |input, output| {
        note(
            "threadTokenUsageUpdated",
            json!({
                "tokenUsage":{"last":{"inputTokens":input,"outputTokens":output},
                    "total":{"inputTokens":input,"outputTokens":output}}
            }),
        )
    };
    parser.accept(delta("before tool")).unwrap();
    parser.accept(usage(10, 2)).unwrap();
    parser.accept(tool("call-a")).unwrap();
    let first = parser.answer();
    assert_eq!(first.text, "before tool");
    assert!(first.usage.is_none());
    parser.answered.insert("call-a".into());
    parser.next_segment();
    parser.accept(delta("before tool")).unwrap();
    parser.accept(tool("call-a")).unwrap();
    parser.accept(usage(10, 2)).unwrap();
    assert!(parser.answer().text.is_empty());
    assert!(parser.response.tool_calls.is_empty());
    parser.accept(usage(14, 5)).unwrap();
    parser
        .accept(note("threadTokenUsageUpdated", json!({"tokenUsage":{}})))
        .unwrap();
    parser
        .accept(note(
            "itemAgentMessageDelta",
            json!({
                "itemId":"message-after","delta":"after tool"
            }),
        ))
        .unwrap();
    parser.accept(done()).unwrap();
    let final_response = parser.answer();
    assert_eq!(final_response.text, "after tool");
    assert!(final_response.usage.is_none());
}

#[test]
fn dots_tool_turn_does_not_bill_last_segment_as_complete_turn() {
    let mut parser = events();
    parser.accept(tool("call-a")).unwrap();
    parser.answered.insert("call-a".into());
    parser.next_segment();
    parser
        .accept(note(
            "threadTokenUsageUpdated",
            json!({
                "tokenUsage":{"last":{"inputTokens":10,"outputTokens":2}}
            }),
        ))
        .unwrap();
    parser.accept(done()).unwrap();
    assert!(parser.answer().usage.is_none());
}

#[test]
fn dots_models_reject_empty_malformed_and_oversized_discovery() {
    for value in [
        json!({}),
        json!({"data":{"values":[]}}),
        json!({"data":{"values":[{"id":"hidden","hidden":true}]}}),
        json!({"data":{"values":[{"id":""}]}}),
        json!({"data":{"values":vec![json!({"id":"fixture"});1001]}}),
    ] {
        assert!(super::super::parse_models(&value).is_err());
    }
    assert_eq!(
        super::super::parse_models(&json!({
            "data":{"values":[{"id":"fixture"},{"model":"fixture"},{"id":"hidden","hidden":true}]}
        }))
        .unwrap(),
        ["fixture"]
    );
}

#[test]
fn dots_resumed_turn_ignores_only_known_old_turn_and_rejects_reused_or_unknown_ids() {
    let mut parser = events();
    parser.accept(delta("first")).unwrap();
    parser.accept(done()).unwrap();
    parser.begin_turn("turn-second".into(), false).unwrap();
    parser.accept(delta("first")).unwrap();
    parser.accept(done()).unwrap();
    assert!(!parser.complete);
    assert!(parser.updates.is_empty());
    assert!(parser
        .accept(note(
            "itemAgentMessageDelta",
            json!({
                "turnId":"turn-unknown","itemId":"x","delta":"bad"
            })
        ))
        .is_err());
    assert!(parser.begin_turn("turn-second".into(), false).is_err());
    assert!(parser.begin_turn("turn-fixture".into(), false).is_err());
}

#[test]
fn dots_terminal_identity_is_checked_before_errors_or_retired_turn_filtering() {
    for (outer, inner) in [
        (Some("turn-second"), Some("turn-foreign")),
        (Some("turn-fixture"), Some("turn-second")),
        (Some("turn-second"), Some("turn-fixture")),
        (Some("turn-second"), None),
        (None, None),
    ] {
        let mut parser = events();
        parser.accept(done()).unwrap();
        parser.begin_turn("turn-second".into(), false).unwrap();
        let mut params = json!({"threadId":"thread-fixture","turn":{
            "status":"TURN_STATUS_FAILED","error":{"code":"RESOURCE_EXHAUSTED"}
        }});
        if let Some(outer) = outer {
            params["turnId"] = json!(outer);
        }
        if let Some(inner) = inner {
            params["turn"]["id"] = json!(inner);
        }
        let error = parser.accept(note("turnCompleted", params)).unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_event_identity"));
        assert_eq!(error.http_status, Some(502));
        assert!(!parser.complete);
        assert!(!error.retryable);
    }
    let mut parser = events();
    parser.accept(done()).unwrap();
    parser.begin_turn("turn-second".into(), false).unwrap();
    parser
        .accept(note(
            "turnCompleted",
            json!({
                "threadId":"thread-fixture","turnId":"turn-fixture",
                "turn":{"id":"turn-fixture","error":{"code":"RESOURCE_EXHAUSTED"}}
            }),
        ))
        .unwrap();
    assert!(!parser.complete);
    let error = parser
        .accept(note(
            "turnCompleted",
            json!({
                "threadId":"thread-fixture","turnId":"turn-second",
                "turn":{"id":"turn-second","error":{"code":"RESOURCE_EXHAUSTED"}}
            }),
        ))
        .unwrap_err();
    assert_eq!(error.http_status, Some(429));
}

#[test]
fn dots_resumed_usage_requires_the_new_turn_identity() {
    let mut parser = events();
    parser.accept(done()).unwrap();
    parser.begin_turn("turn-second".into(), false).unwrap();
    parser
        .accept(note(
            "threadTokenUsageUpdated",
            json!({
                "tokenUsage":{"last":{"inputTokens":99,"outputTokens":99}}
            }),
        ))
        .unwrap();
    assert!(parser.response.usage.is_none());
    parser
        .accept(note(
            "threadTokenUsageUpdated",
            json!({
                "turnId":"turn-second","tokenUsage":{"last":{"inputTokens":3,"outputTokens":4}}
            }),
        ))
        .unwrap();
    assert_eq!(parser.response.usage.as_ref().unwrap().total_tokens, 7);
}

#[test]
fn dots_thread_replay_id_memory_is_bounded_across_turns() {
    let mut parser = events();
    for index in 0..4096 {
        parser
            .accept(note(
                "itemAgentMessageDelta",
                json!({
                    "itemId":format!("item-{index}"),"delta":"x"
                }),
            ))
            .unwrap();
    }
    parser.discard_response_body();
    parser.begin_turn("turn-second".into(), false).unwrap();
    assert_eq!(
        parser
            .accept(note(
                "itemAgentMessageDelta",
                json!({
                    "turnId":"turn-second","itemId":"overflow","delta":"bad"
                })
            ))
            .unwrap_err()
            .code
            .as_deref(),
        Some("dots_item_limit")
    );
}
