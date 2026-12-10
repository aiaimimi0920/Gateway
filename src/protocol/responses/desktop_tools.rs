//! Inline native tool declarations are not top-level functions or ordinary messages.
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind};

pub(crate) fn has_desktop_tool_envelope(req: &CanonicalRelayRequest) -> bool {
    req.endpoint_kind == EndpointKind::Responses
        && (req.raw_body["input"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                item["type"] == "additional_tools"
                    || (item["type"] == "function_call" && item.get("namespace").is_some())
            })
        }) || req.raw_body["tools"]
            .as_array()
            .is_some_and(|tools| tools.iter().any(|tool| tool["type"] == "namespace")))
}

#[cfg(test)]
pub(crate) fn desktop_tools_fixture(model: &str, stream: bool) -> serde_json::Value {
    // Wire structure from the installed Desktop app-server capture; content is synthetic.
    serde_json::json!({
        "model": model,
        "input": [
            {"type":"additional_tools","role":"developer","id":"tools_fixture",
             "tools":[{"type":"namespace","name":"fixture","tools":[
                 {"type":"function","name":"fixture_function","parameters":{"type":"object"}}
             ]}]},
            {"type":"message","role":"developer","id":"msg_instructions",
             "content":[{"type":"input_text","text":"Local fixture"}]},
            {"type":"message","role":"user","id":"msg_question",
             "content":[{"type":"input_text","text":"法国的首都在哪里？"}]}
        ],
        "stream": stream,
        "store": false,
        "tool_choice": "auto",
        "parallel_tool_calls": false,
        "include": ["reasoning.encrypted_content"],
        "reasoning": {"effort":"low","context":"all_turns"},
        "text": {"verbosity":"medium"},
        "prompt_cache_key": "fixture",
        "client_metadata": {"thread_id":"fixture","turn_id":"fixture"}
    })
}
