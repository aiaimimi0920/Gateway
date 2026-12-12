//! Bounded inline media admission: never fetch caller URLs or resolve local paths/file IDs.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Map, Value};

use super::Fail;

const INPUT_MIMES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "audio/wav",
    "audio/x-wav",
    "audio/mpeg",
    "audio/mp3",
    "audio/ogg",
    "audio/flac",
    "audio/aac",
    "audio/mp4",
    "audio/webm",
    "video/mp4",
    "video/webm",
    "video/quicktime",
    "video/mpeg",
    "application/pdf",
];
pub(super) const MEDIA_INPUT_LIMIT: usize = 6 * 1024 * 1024;
pub(super) const RESPONSE_LIMIT: usize = 32 * 1024 * 1024;
pub(super) const OUTPUT_MEDIA_LIMIT: usize = 20 * 1024 * 1024;
const MEDIA_PART_LIMIT: usize = 16;

/// Running totals shared by every content block (including the system instruction).
#[derive(Default)]
pub(super) struct Budget {
    bytes: usize,
    parts: usize,
}

/// Strict canonical base64 only: the binding is the literal string, so a
/// non-canonical encoding would bind different bytes than Google decodes.
pub(super) fn media_bytes(data: &Value, limit: usize) -> Result<Vec<u8>, Fail> {
    let Some(data) = data.as_str() else {
        return Err(Fail("aistudio_http_media_limit"));
    };
    if data.len() > limit.div_ceil(3) * 4 {
        return Err(Fail("aistudio_http_media_limit"));
    }
    if data.is_empty() || data.len() % 4 != 0 {
        return Err(Fail("aistudio_http_media_base64_invalid"));
    }
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| Fail("aistudio_http_media_base64_invalid"))?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(Fail("aistudio_http_media_limit"));
    }
    if STANDARD.encode(&bytes) != data {
        return Err(Fail("aistudio_http_media_base64_invalid"));
    }
    Ok(bytes)
}

fn fields<'a>(value: &'a Value, names: &[&str]) -> Result<&'a Map<String, Value>, Fail> {
    match value.as_object() {
        Some(map) if map.keys().all(|key| names.contains(&key.as_str())) => Ok(map),
        _ => Err(Fail("aistudio_http_parts_invalid")),
    }
}

fn inline(mime: &Value, data: &Value) -> Value {
    json!({"inlineData": {"mimeType": mime, "data": data}})
}

/// Only `data:<mime>;base64,<payload>` URIs; remote or local references are refused.
pub(super) fn data_part(uri: &Value) -> Result<Value, Fail> {
    let remote = || Fail("aistudio_http_remote_media_unsupported");
    let rest = uri
        .as_str()
        .and_then(|s| s.strip_prefix("data:"))
        .ok_or_else(remote)?;
    let (mime, data) = rest.split_once(";base64,").ok_or_else(remote)?;
    let mime_ok = !mime.is_empty()
        && mime
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b".+/-".contains(&c));
    let data_ok = !data.is_empty()
        && data
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c));
    if !mime_ok || !data_ok {
        return Err(remote());
    }
    Ok(inline(&json!(mime), &json!(data)))
}

/// Normalize OpenAI / snake_case media shapes. Names are metadata, never paths.
fn input_part(part: &Value) -> Result<Value, Fail> {
    match part.get("type").and_then(Value::as_str) {
        Some("input_audio") => {
            fields(part, &["type", "input_audio"])?;
            let audio = fields(&part["input_audio"], &["format", "data"])?;
            let mime = match audio.get("format").and_then(Value::as_str) {
                Some("wav") => "audio/wav",
                Some("mp3") => "audio/mpeg",
                Some("flac") => "audio/flac",
                Some("ogg") => "audio/ogg",
                Some("m4a") => "audio/mp4",
                Some("webm") => "audio/webm",
                _ => return Err(Fail("aistudio_http_media_type_unsupported")),
            };
            return Ok(inline(
                &json!(mime),
                &audio.get("data").cloned().unwrap_or_default(),
            ));
        }
        Some(kind @ ("file" | "input_file")) => {
            let nested = kind == "file";
            fields(
                part,
                if nested {
                    &["type", "file"]
                } else {
                    &["type", "filename", "file_data"]
                },
            )?;
            let file = if nested { &part["file"] } else { part };
            let names: &[&str] = if nested {
                &["filename", "file_data"]
            } else {
                &["type", "filename", "file_data"]
            };
            let file = fields(file, names)?;
            if let Some(name) = file.get("filename").filter(|v| !v.is_null()) {
                if !name.as_str().is_some_and(|s| s.chars().count() <= 1024) {
                    return Err(Fail("aistudio_http_parts_invalid"));
                }
            }
            return data_part(file.get("file_data").unwrap_or(&Value::Null));
        }
        _ => {}
    }
    if let Some(data) = part.get("inline_data").filter(|v| truthy(v)) {
        fields(part, &["inline_data"])?;
        let data = fields(data, &["mime_type", "data"])?;
        let get = |key| data.get(key).cloned().unwrap_or_default();
        return Ok(inline(&get("mime_type"), &get("data")));
    }
    if let Some(file) = part.get("file_data").filter(|v| truthy(v)) {
        fields(part, &["file_data"])?;
        let file = fields(file, &["mime_type", "file_uri"])?;
        return data_part(file.get("file_uri").unwrap_or(&Value::Null));
    }
    Ok(part.clone())
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
}

/// Encode one content block into Playground part tuples: `[null, text]` or
/// `[null, null, [mime, base64]]`.
pub(super) fn encode_parts(
    parts: &Value,
    budget: &mut Budget,
    text_only: bool,
) -> Result<Vec<Value>, Fail> {
    let invalid = || Fail("aistudio_http_parts_invalid");
    let parts = parts
        .as_array()
        .filter(|p| (1..=256).contains(&p.len()))
        .ok_or_else(invalid)?;
    parts
        .iter()
        .map(|part| {
            let part = input_part(part)?;
            let map = part
                .as_object()
                .filter(|m| m.len() == 1)
                .ok_or_else(invalid)?;
            if let Some(text) = map.get("text").and_then(Value::as_str) {
                return Ok(json!([null, text]));
            }
            if text_only {
                return Err(Fail("aistudio_http_system_text_only"));
            }
            let mut inline = map.get("inlineData").cloned();
            if let Some(file) = map.get("fileData") {
                fields(file, &["fileUri", "mimeType"])?;
                // The data URI is authoritative; never guess a type from a URL suffix.
                let mut part = data_part(file.get("fileUri").unwrap_or(&Value::Null))?;
                inline = Some(part["inlineData"].take());
            }
            let unsupported = || Fail("aistudio_http_media_type_unsupported");
            let inline = inline.ok_or_else(unsupported)?;
            let media = fields(&inline, &["mimeType", "data"]).map_err(|_| unsupported())?;
            let mime = media
                .get("mimeType")
                .and_then(Value::as_str)
                .ok_or_else(unsupported)?;
            if !INPUT_MIMES.contains(&mime) {
                return Err(unsupported());
            }
            let data = media.get("data").unwrap_or(&Value::Null);
            budget.bytes += media_bytes(data, MEDIA_INPUT_LIMIT)?.len();
            budget.parts += 1;
            if budget.bytes > MEDIA_INPUT_LIMIT || budget.parts > MEDIA_PART_LIMIT {
                return Err(Fail("aistudio_http_media_limit"));
            }
            Ok(json!([null, null, [mime, data]]))
        })
        .collect()
}
