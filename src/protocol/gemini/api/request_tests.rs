use std::collections::HashMap;

use serde_json::json;

use super::*;
use crate::protocol::{
    anthropic::normalize_messages,
    canonical::{CanonicalMessage, EndpointKind, ProtocolFamily},
    gemini::api::build_text_request_body,
    openai::normalize_chat_completions,
    responses::normalize_responses,
};

fn base_request() -> CanonicalRelayRequest {
    CanonicalRelayRequest {
        protocol_family: ProtocolFamily::OpenAi,
        endpoint_kind: EndpointKind::ChatCompletions,
        requested_model: Some("gemini-2.5-pro".to_string()),
        stream: false,
        messages: vec![
            CanonicalMessage {
                role: MessageRole::System,
                content: vec![ContentPart::Text {
                    text: "Be helpful.".to_string(),
                }],
                name: None,
                tool_call_id: None,
                tool_calls: vec![],
            },
            CanonicalMessage {
                role: MessageRole::User,
                content: vec![ContentPart::Text {
                    text: "hi".to_string(),
                }],
                name: None,
                tool_call_id: None,
                tool_calls: vec![],
            },
        ],
        tools: vec![],
        tool_choice: None,
        reasoning: None,
        metadata: None,
        raw_body: json!({}),
        previous_response_id: None,
        explicit_session_key: None,
        extra: HashMap::new(),
    }
}

#[test]
fn floating_flash_explicit_minimal_is_clamped_without_losing_other_config() {
    let req = normalize_chat_completions(json!({
        "model":"gemini-flash-latest","messages":[{"role":"user","content":"hello"}],
        "generationConfig":{"thinkingConfig":{"thinkingLevel":"minimal","includeThoughts":true}}
    }))
    .unwrap();
    for (model, expected) in [
        ("gemini-flash-latest", "LOW"),
        ("gemini-3-flash-preview", "MINIMAL"),
    ] {
        let body = build_text_request_body(&req, model);
        assert_eq!(
            body["generationConfig"]["thinkingConfig"],
            json!({"thinkingLevel":expected,"includeThoughts":true})
        );
    }
}

#[test]
fn packs_tools_and_tool_choice() {
    let mut req = base_request();
    req.tools.push(CanonicalTool {
        tool_type: "function".to_string(),
        name: Some("weather".to_string()),
        description: Some("Get weather".to_string()),
        input_schema: Some(json!({"type":"object"})),
        raw: HashMap::new(),
    });
    req.tool_choice = Some(json!("required"));
    let body = pack_request(&req, "gemini-2.5-pro", false);
    assert_eq!(
        body["tools"][0]["functionDeclarations"][0]["name"],
        "weather"
    );
    assert_eq!(body["toolConfig"]["functionCallingConfig"]["mode"], "ANY");
}

#[test]
fn packs_tool_result_using_function_response() {
    let mut req = base_request();
    req.messages.push(CanonicalMessage {
        role: MessageRole::Assistant,
        content: vec![],
        name: None,
        tool_call_id: None,
        tool_calls: vec![CanonicalToolCall {
            id: Some("call_1".to_string()),
            call_type: "function".to_string(),
            name: Some("weather".to_string()),
            arguments: Some("{\"city\":\"Hangzhou\"}".to_string()),
            raw: HashMap::new(),
        }],
    });
    req.messages.push(CanonicalMessage {
        role: MessageRole::Tool,
        content: vec![ContentPart::Text {
            text: "{\"ok\":true}".to_string(),
        }],
        name: None,
        tool_call_id: Some("call_1".to_string()),
        tool_calls: vec![],
    });
    let body = pack_request(&req, "gemini-2.5-pro", false);
    assert_eq!(
        body["contents"][2]["parts"][0]["functionResponse"]["name"],
        "weather"
    );
}

#[test]
fn packs_common_generation_fields_into_generation_config() {
    let mut req = base_request();
    req.extra.insert("temperature".to_string(), json!(0));
    req.extra.insert("top_p".to_string(), json!(0.5));
    req.extra.insert("max_tokens".to_string(), json!(128));
    req.extra
        .insert("stop".to_string(), json!(["done", "halt"]));
    let body = pack_request(&req, "gemini-2.5-pro", false);
    assert_eq!(body["generationConfig"]["temperature"], json!(0));
    assert_eq!(body["generationConfig"]["topP"], json!(0.5));
    assert_eq!(body["generationConfig"]["maxOutputTokens"], json!(128));
    assert_eq!(
        body["generationConfig"]["stopSequences"],
        json!(["done", "halt"])
    );
    assert!(body.get("temperature").is_none());
    assert!(body.get("top_p").is_none());
    assert!(body.get("max_tokens").is_none());
    assert!(body.get("stop").is_none());
}

#[test]
fn openai_reasoning_effort_maps_to_thinking_level_on_gemini_3_4_and_latest_aliases() {
    for (model, effort, expected_level) in [
        ("gemini-flash-lite-latest", "none", "MINIMAL"),
        ("gemini-flash-lite-latest", "minimal", "MINIMAL"),
        ("gemini-flash-lite-latest", "low", "LOW"),
        ("gemini-flash-lite-latest", "medium", "MEDIUM"),
        ("gemini-flash-lite-latest", "high", "HIGH"),
        ("gemini-flash-latest", "low", "LOW"),
        ("gemini-flash-latest", "minimal", "LOW"),
        ("models/gemini-flash-latest", "none", "LOW"),
        ("gemini-3.5-flash-lite", "minimal", "MINIMAL"),
        ("gemini-3-flash-preview", "high", "HIGH"),
        ("gemini-3.1-pro-preview", "minimal", "LOW"),
        ("gemini-pro-latest", "none", "LOW"),
        ("gemini-4-argon", "xhigh", "HIGH"),
        ("gemini-4-neon", "xhigh", "XHIGH"),
    ] {
        let req = normalize_chat_completions(json!({
            "model": model,
            "messages": [{"role": "user", "content": "hello"}],
            "reasoning_effort": effort,
            "stream_options": {"include_usage": true},
            "parallel_tool_calls": true,
            "service_tier": "auto",
            "store": false,
            "metadata": {"trace": "1"}
        }))
        .unwrap();
        let body = build_text_request_body(&req, model);
        assert!(
            body.get("reasoning_effort").is_none(),
            "must strip top-level reasoning_effort for {model}"
        );
        for forbidden in [
            "stream_options",
            "parallel_tool_calls",
            "service_tier",
            "store",
            "metadata",
            "thinkingConfig",
        ] {
            assert!(
                body.get(forbidden).is_none(),
                "must not leak {forbidden} at top level"
            );
        }
        assert_eq!(
            body["generationConfig"]["thinkingConfig"]["thinkingLevel"],
            json!(expected_level),
            "{model} + {effort}"
        );
        assert!(
            body["generationConfig"]["thinkingConfig"]
                .get("thinkingBudget")
                .is_none(),
            "must not mix thinkingBudget and thinkingLevel"
        );
    }
}

#[test]
fn openai_reasoning_effort_maps_to_thinking_budget_on_gemini_2_5_and_omits_on_non_thinking_models()
{
    for (model, effort, expected_budget) in [
        ("gemini-2.5-flash", "none", 0),
        ("gemini-2.5-flash-lite", "low", 1024),
        ("gemini-2.5-flash", "medium", 8192),
        ("gemini-2.5-pro", "none", 128),
        ("gemini-2.5-pro", "high", 24576),
    ] {
        let req = normalize_chat_completions(json!({
            "model": model,
            "messages": [{"role": "user", "content": "hello"}],
            "reasoning_effort": effort
        }))
        .unwrap();
        let body = build_text_request_body(&req, model);
        assert!(body.get("reasoning_effort").is_none());
        assert_eq!(
            body["generationConfig"]["thinkingConfig"]["thinkingBudget"],
            json!(expected_budget),
            "{model} + {effort}"
        );
    }

    for non_thinking in [
        "gemma-4-31b-it",
        "lyria-3.5",
        "nano-banana-pro-preview",
        "gemini-3.5-transcribe",
        "gemini-2.5-flash-image",
        "deep-research-preview-04-2026",
        "antigravity-preview-latest",
    ] {
        let req = normalize_chat_completions(json!({
            "model": non_thinking,
            "messages": [{"role": "user", "content": "hello"}],
            "reasoning_effort": "medium"
        }))
        .unwrap();
        let body = build_text_request_body(&req, non_thinking);
        assert!(
            body.get("reasoning_effort").is_none(),
            "must strip reasoning_effort on {non_thinking}"
        );
        assert!(
            body.pointer("/generationConfig/thinkingConfig").is_none(),
            "must not emit thinkingConfig on {non_thinking}"
        );
    }
}

#[test]
fn responses_and_anthropic_reasoning_and_structured_outputs_map_into_generation_config() {
    let resp_req = normalize_responses(json!({
        "model": "gemini-flash-lite-latest",
        "input": "return json",
        "reasoning": {"effort": "low", "summary": "auto"},
        "text": {
            "format": {
                "type": "json_schema",
                "name": "answer",
                "schema": {"type": "object", "properties": {"ok": {"type": "boolean"}}}
            }
        }
    }))
    .unwrap();
    let resp_body = build_text_request_body(&resp_req, "gemini-flash-lite-latest");
    assert!(resp_body.get("thinkingConfig").is_none());
    assert!(resp_body.get("text").is_none());
    assert_eq!(
        resp_body["generationConfig"]["thinkingConfig"]["thinkingLevel"],
        "LOW"
    );
    assert_eq!(
        resp_body["generationConfig"]["responseMimeType"],
        "application/json"
    );
    assert_eq!(
        resp_body["generationConfig"]["responseJsonSchema"]["type"],
        "object"
    );

    let ant_req = normalize_messages(json!({
        "model": "gemini-2.5-flash",
        "max_tokens": 1024,
        "thinking": {"type": "enabled", "budget_tokens": 4096},
        "messages": [{"role": "user", "content": "solve"}]
    }))
    .unwrap();
    let ant_body = build_text_request_body(&ant_req, "gemini-2.5-flash");
    assert!(ant_body.get("thinkingConfig").is_none());
    assert_eq!(
        ant_body["generationConfig"]["thinkingConfig"]["thinkingBudget"],
        4096
    );

    let google_extra_req = normalize_chat_completions(json!({
        "model": "gemini-flash-lite-latest",
        "messages": [
            {
                "role": "user",
                "content": [
                    {"type": "text", "text": "describe"},
                    {"type": "image_url", "image_url": {"url": "data:image/png;base64,iVBORw0KGgo="}}
                ]
            }
        ],
        "presence_penalty": 0.25,
        "frequency_penalty": 0.5,
        "seed": 42,
        "google": {
            "thinking_config": {"thinking_level": "medium", "include_thoughts": true}
        }
    }))
    .unwrap();
    let google_body = build_text_request_body(&google_extra_req, "gemini-flash-lite-latest");
    assert!(google_body.get("google").is_none());
    assert_eq!(google_body["generationConfig"]["presencePenalty"], 0.25);
    assert_eq!(google_body["generationConfig"]["frequencyPenalty"], 0.5);
    assert_eq!(google_body["generationConfig"]["seed"], 42);
    assert_eq!(
        google_body["generationConfig"]["thinkingConfig"],
        json!({"thinkingLevel": "MEDIUM", "includeThoughts": true})
    );
    assert_eq!(
        google_body["contents"][0]["parts"][1]["inlineData"]["mimeType"],
        "image/png"
    );
}
