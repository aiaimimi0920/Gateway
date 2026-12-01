//! Valid three-protocol SSE transcripts from the router loopback peer.
use super::*;

pub(super) fn request(endpoint: &str) -> Value {
    let schema = json!({"type":"object","properties":{},"additionalProperties":false});
    let mut body = json!({"model":"big-pickle","stream":true});
    match endpoint {
        "chat/completions" => {
            body["max_tokens"] = json!(16);
            body["messages"] = json!([
                {"role":"developer","content":[{"type":"text","text":"first","cache_control":{"type":"ephemeral"}},{"type":"text","text":"second"}]},
                {"role":"system","content":"later policy"},
                {"role":"assistant","content":null,"tool_calls":[{"id":"old_call","type":"function","function":{"name":"lookup_weather","arguments":"{}"}}]},
                {"role":"tool","tool_call_id":"old_call","content":"old result"},
                {"role":"user","content":"hi"}
            ]);
            body["tools"] = json!([{"type":"function","function":{"name":"lookup_weather","parameters":schema,"strict":true}}]);
        }
        "responses" => {
            body["max_output_tokens"] = json!(16);
            body["instructions"] = json!("keep instructions");
            body["input"] = json!([
                {"type":"function_call","call_id":"old_call","name":"lookup_weather","arguments":"{}"},
                {"type":"function_call_output","call_id":"old_call","output":"old result"},
                {"role":"user","content":"hi"}
            ]);
            body["tools"] = json!([{"type":"function","name":"lookup_weather","parameters":schema,"strict":true}]);
        }
        "messages" => {
            body["max_tokens"] = json!(16);
            body["system"] = json!([
                {"type":"text","text":"first","cache_control":{"type":"ephemeral"}},
                {"type":"text","text":"second","cache_control":{"type":"ephemeral","ttl":"1h"}}
            ]);
            body["messages"] = json!([
                {"role":"assistant","content":[{"type":"tool_use","id":"old_call","name":"lookup_weather","input":{}}]},
                {"role":"user","content":[{"type":"tool_result","tool_use_id":"old_call","content":"old result"}]},
                {"role":"user","content":"hi"}
            ]);
            body["tools"] = json!([{"name":"lookup_weather","input_schema":schema}]);
        }
        _ => unreachable!(),
    }
    body
}

pub(super) fn sse(endpoint: &str, name: &str) -> Vec<u8> {
    let frames = match endpoint {
        "chat/completions" => vec![
            json!({"id":"chatcmpl_free","object":"chat.completion.chunk","model":"big-pickle","choices":[{"index":0,"delta":{"role":"assistant","content":"safe-prefix"},"finish_reason":null}]}),
            json!({"id":"chatcmpl_free","object":"chat.completion.chunk","model":"big-pickle","choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_1","type":"function","function":{"name":name,"arguments":"{}"}}]},"finish_reason":null}]}),
            json!({"id":"chatcmpl_free","object":"chat.completion.chunk","model":"big-pickle","choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}),
        ],
        "responses" => {
            let item = json!({"type":"function_call","id":"fc_1","call_id":"call_1","name":name,"arguments":"{}","status":"completed"});
            let mut initial = item.clone();
            initial["arguments"] = json!("");
            initial["status"] = json!("in_progress");
            vec![
                json!({"type":"response.created","response":{"id":"resp_free","object":"response","model":"big-pickle","status":"in_progress","output":[]}}),
                json!({"type":"response.output_item.added","output_index":0,"item":initial}),
                json!({"type":"response.function_call_arguments.delta","item_id":"fc_1","output_index":0,"delta":"{}"}),
                json!({"type":"response.function_call_arguments.done","item_id":"fc_1","output_index":0,"arguments":"{}"}),
                json!({"type":"response.output_item.done","output_index":0,"item":item}),
                json!({"type":"response.completed","response":{"id":"resp_free","object":"response","model":"big-pickle","status":"completed","output":[item],"usage":{"input_tokens":3,"output_tokens":2,"total_tokens":5}}}),
            ]
        }
        "messages" => vec![
            json!({"type":"message_start","message":{"id":"msg_free","type":"message","role":"assistant","model":"big-pickle","content":[],"usage":{"input_tokens":3,"output_tokens":0}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"call_1","name":name,"input":{}}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{}"}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":2}}),
            json!({"type":"message_stop"}),
        ],
        _ => unreachable!(),
    };
    let mut bytes = Vec::new();
    for frame in frames {
        let event = if endpoint == "chat/completions" {
            String::new()
        } else {
            format!("event: {}\n", frame["type"].as_str().unwrap())
        };
        bytes.extend_from_slice(format!("{event}data: {frame}\n\n").as_bytes());
    }
    if endpoint == "chat/completions" {
        bytes.extend_from_slice(b"data: [DONE]\n\n");
    }
    bytes
}
