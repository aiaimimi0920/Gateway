//! Playground JSON+protobuf codec. EOF without a terminal candidate is never success.
use serde_json::{json, Value};

use super::generation::generation_config;
use super::parts::{encode_parts, Budget};
use super::Fail;

const BINDING_LIMIT: usize = 9 * 1024 * 1024;
const VISIBLE_TEXT_LIMIT: usize = 8192;

/// Parse a JSON+protobuf body. Google may omit null array members (`[,1]`), so
/// a strict parse failure is retried with the holes filled in.
pub(super) fn parse_wire(text: &str) -> Result<Value, Fail> {
    // JavaScript surfaced JSON syntax errors as the generic request failure.
    let invalid = || Fail("aistudio_http_request_failed");
    let text = text
        .strip_prefix(")]}'\r\n")
        .or_else(|| text.strip_prefix(")]}'\n"))
        .unwrap_or(text);
    if let Ok(value) = serde_json::from_str(text) {
        return Ok(value);
    }
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len() + 16);
    let (mut quoted, mut escaped, mut previous, mut start) = (false, false, 0u8, 0usize);
    // Multi-byte UTF-8 never contains ASCII bytes, so byte scanning keeps slices on char boundaries.
    for (index, &c) in bytes.iter().enumerate() {
        if quoted {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                quoted = false;
            }
            continue;
        }
        if c == b'"' {
            quoted = true;
        }
        if c == b',' && matches!(previous, b'[' | b',') || c == b']' && previous == b',' {
            output.push_str(&text[start..index]);
            output.push_str("null");
            start = index;
        }
        if !c.is_ascii_whitespace() {
            previous = c;
        }
    }
    output.push_str(&text[start..]);
    serde_json::from_str(&output).map_err(|_| invalid())
}

fn truthy_str(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// Google binds every content part in order, including inline bytes.
fn request_binding(contents: &[Value]) -> Result<String, Fail> {
    let mut pieces = Vec::new();
    for content in contents {
        for part in content[0].as_array().into_iter().flatten() {
            let piece = truthy_str(part.get(1))
                .or_else(|| truthy_str(part.get(2).and_then(|m| m.get(1))))
                .or_else(|| truthy_str(part.get(5).and_then(|f| f.get(0))))
                .unwrap_or("");
            pieces.push(piece);
        }
    }
    let binding = pieces.join(" ");
    if binding.trim().is_empty() || binding.len() > BINDING_LIMIT {
        return Err(Fail("aistudio_http_prompt_limit"));
    }
    Ok(binding)
}

fn valid_model(model: &str) -> bool {
    (1..=128).contains(&model.len())
        && model
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

pub(super) struct WireRequest {
    pub(super) wire: Vec<Value>,
    pub(super) binding: String,
}

pub(super) fn build_wire(body: &Value, model: &str) -> Result<WireRequest, Fail> {
    let model = model.strip_prefix("models/").unwrap_or(model);
    let invalid = || Fail("aistudio_http_request_invalid");
    let contents = body.get("contents").and_then(Value::as_array);
    let contents = contents.filter(|c| (1..=128).contains(&c.len()) && valid_model(model));
    let contents = contents.ok_or_else(invalid)?;
    let mut budget = Budget::default();
    let mut encoded = Vec::with_capacity(contents.len());
    for content in contents {
        let role = match content.get("role") {
            None | Some(Value::Null) => "user",
            Some(Value::String(role)) if role == "user" || role == "model" => role,
            Some(_) => return Err(Fail("aistudio_http_role_invalid")),
        };
        let parts = encode_parts(
            content.get("parts").unwrap_or(&Value::Null),
            &mut budget,
            false,
        )?;
        encoded.push(json!([parts, role]));
    }
    let visible: Vec<&str> = encoded
        .iter()
        .flat_map(|c| c[0].as_array().into_iter().flatten())
        .map(|part| part.get(1).and_then(Value::as_str).unwrap_or(""))
        .collect();
    if visible.join(" ").len() > VISIBLE_TEXT_LIMIT {
        return Err(Fail("aistudio_http_prompt_limit"));
    }
    let config = generation_config(body.get("generationConfig"))?;
    if body
        .get("tools")
        .and_then(Value::as_array)
        .is_some_and(|t| !t.is_empty())
    {
        return Err(Fail("aistudio_http_option_unsupported"));
    }
    let mut wire = vec![Value::Null; 11];
    wire[0] = json!(format!("models/{model}"));
    wire[1] = Value::Array(encoded);
    wire[3] = config;
    wire[10] = json!(1);
    let system = body
        .get("systemInstruction")
        .filter(|v| !v.is_null())
        .or_else(|| body.get("system_instruction"));
    if let Some(system) = system.filter(|v| !matches!(v, Value::Null | Value::Bool(false))) {
        let parts = encode_parts(
            system.get("parts").unwrap_or(&Value::Null),
            &mut budget,
            true,
        )?;
        wire[5] = json!([parts, "user"]);
    }
    let binding = request_binding(wire[1].as_array().map_or(&[], Vec::as_slice))?;
    Ok(WireRequest { wire, binding })
}
