use serde_json::{json, Value};

use crate::protocol::canonical::{
    CanonicalMessage, CanonicalRelayRequest, CanonicalTool, CanonicalToolCall, ContentPart,
    MessageRole,
};
use crate::protocol::tool_choice;

pub fn pack_request(req: &CanonicalRelayRequest, model: &str, stream: bool) -> Value {
    let mut body = json!({
        "model": model,
        "contents": build_contents(req),
    });

    if let Some(system) = req.system_message().filter(|value| !value.is_empty()) {
        body["system_instruction"] = json!({
            "parts": [{"text": system}]
        });
    }

    if !req.tools.is_empty() {
        body["tools"] = json!([{
            "functionDeclarations": req.tools.iter().map(pack_tool).collect::<Vec<_>>()
        }]);
    }

    if let Some(tool_choice) = pack_tool_choice(req.tool_choice.as_ref()) {
        body["toolConfig"] = json!({
            "functionCallingConfig": tool_choice
        });
    }

    if stream {
        body["stream"] = json!(true);
    }

    super::generation_config::apply_generation_and_extra_fields(req, &mut body);
    super::thinking::apply_thinking_and_google_extensions(req, model, &mut body);

    body
}

fn build_contents(req: &CanonicalRelayRequest) -> Vec<Value> {
    let mut contents = Vec::new();
    for (index, msg) in req.messages.iter().enumerate() {
        if msg.role == MessageRole::System {
            continue;
        }
        if let Some(value) = pack_message(req, index, msg) {
            contents.push(value);
        }
    }
    contents
}

fn pack_message(
    req: &CanonicalRelayRequest,
    index: usize,
    msg: &CanonicalMessage,
) -> Option<Value> {
    match msg.role {
        MessageRole::System => None,
        MessageRole::User => Some(json!({
            "role": "user",
            "parts": pack_parts(&msg.content),
        })),
        MessageRole::Assistant => {
            let mut parts = pack_parts(&msg.content);
            for tool_call in &msg.tool_calls {
                parts.push(pack_tool_call(tool_call));
            }
            Some(json!({
                "role": "model",
                "parts": parts,
            }))
        }
        MessageRole::Tool => {
            let tool_name = msg
                .name
                .clone()
                .or_else(|| find_tool_name(&req.messages[..index], msg.tool_call_id.as_deref()));
            Some(json!({
                "role": "user",
                "parts": [{
                    "functionResponse": {
                        "name": tool_name.unwrap_or_else(|| "unknown".to_string()),
                        "response": pack_tool_result_payload(msg),
                    }
                }]
            }))
        }
    }
}

fn pack_parts(parts: &[ContentPart]) -> Vec<Value> {
    if parts.is_empty() {
        return vec![json!({"text": ""})];
    }

    parts
        .iter()
        .map(|part| match part {
            ContentPart::Text { text } => json!({"text": text}),
            ContentPart::ImageUrl { image_url, .. } => json!({
                "fileData": {
                    "fileUri": image_url,
                    "mimeType": guess_image_mime(image_url),
                }
            }),
            ContentPart::Json { value } => json!({"text": value.to_string()}),
            ContentPart::Raw { value } => value.clone(),
        })
        .collect()
}

fn pack_tool(tool: &CanonicalTool) -> Value {
    json!({
        "name": tool.name,
        "description": tool.description,
        "parameters": tool
            .input_schema
            .clone()
            .unwrap_or_else(|| json!({"type":"object","properties":{}})),
    })
}

fn pack_tool_call(tool_call: &CanonicalToolCall) -> Value {
    json!({
        "functionCall": {
            "id": tool_call.id,
            "name": tool_call.name,
            "args": tool_call
                .arguments
                .as_deref()
                .and_then(|value| serde_json::from_str::<Value>(value).ok())
                .unwrap_or_else(|| json!({})),
        }
    })
}

fn pack_tool_result_payload(msg: &CanonicalMessage) -> Value {
    if msg.content.len() == 1 {
        if let ContentPart::Json { value } = &msg.content[0] {
            return value.clone();
        }
    }
    if msg.content.len() == 1 {
        if let Some(text) = msg.content[0].as_text() {
            if let Ok(value) = serde_json::from_str::<Value>(text) {
                return value;
            }
            return json!({ "content": text });
        }
    }
    json!({
        "content": msg.text_content(),
    })
}

fn pack_tool_choice(tool_choice: Option<&Value>) -> Option<Value> {
    tool_choice::pack_gemini_tool_choice(tool_choice)
}

fn find_tool_name(history: &[CanonicalMessage], tool_call_id: Option<&str>) -> Option<String> {
    let tool_call_id = tool_call_id?;
    history.iter().rev().find_map(|message| {
        message.tool_calls.iter().find_map(|tool_call| {
            if tool_call.id.as_deref() == Some(tool_call_id) {
                tool_call.name.clone()
            } else {
                None
            }
        })
    })
}

fn guess_image_mime(image_url: &str) -> &'static str {
    let lower = image_url.to_ascii_lowercase();
    if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else {
        "image/png"
    }
}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
