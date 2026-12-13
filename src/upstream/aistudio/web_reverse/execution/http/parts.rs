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
const VISIBLE_TEXT_LIMIT: usize = 8192;

/// Running totals shared by every content block (including the system instruction).
#[derive(Default)]
pub(super) struct Budget {
    bytes: usize,
    parts: usize,
    visible_bytes: usize,
    has_content: bool,
}

impl Budget {
    // The bound is on contents' text joined with a space for each part boundary,
    // including media. System instructions are covered by the whole-envelope cap.
    fn admit_content(&mut self, text: Option<&str>) -> Result<(), Fail> {
        self.visible_bytes += usize::from(self.has_content) + text.map_or(0, str::len);
        self.has_content = true;
        if self.visible_bytes > VISIBLE_TEXT_LIMIT {
            return Err(Fail("aistudio_http_prompt_limit"));
        }
        Ok(())
    }
}

/// Malformed upstream bytes must never be reported as a caller's input error.
pub(super) fn media_bytes(data: &Value, limit: usize) -> Result<Vec<u8>, Fail> {
    let data = data
        .as_str()
        .ok_or(Fail("aistudio_http_response_invalid"))?;
    decode_media(data, limit).map_err(|error| match error {
        Fail("aistudio_http_media_limit") => Fail("aistudio_http_response_limit"),
        _ => Fail("aistudio_http_response_invalid"),
    })
}

/// Strict canonical base64 only: the binding is the literal string, so a
/// non-canonical encoding would bind different bytes than Google decodes.
fn decode_media(data: &str, limit: usize) -> Result<Vec<u8>, Fail> {
    if data.len() > limit.div_ceil(3) * 4 {
        return Err(Fail("aistudio_http_media_limit"));
    }
    if data.is_empty() || data.len() % 4 != 0 {
        return Err(Fail("aistudio_http_media_base64_invalid"));
    }
    // STANDARD requires canonical padding and rejects nonzero trailing bits.
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| Fail("aistudio_http_media_base64_invalid"))?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(Fail("aistudio_http_media_limit"));
    }
    Ok(bytes)
}

fn fields<'a>(value: &'a Value, names: &[&str]) -> Result<&'a Map<String, Value>, Fail> {
    match value.as_object() {
        Some(map) if map.keys().all(|key| names.contains(&key.as_str())) => Ok(map),
        _ => Err(Fail("aistudio_http_parts_invalid")),
    }
}

struct Inline<'a> {
    mime: &'a str,
    data: &'a str,
}

fn inline<'a>(mime: Option<&'a str>, data: Option<&'a Value>) -> Result<Inline<'a>, Fail> {
    Ok(Inline {
        mime: mime.ok_or(Fail("aistudio_http_media_type_unsupported"))?,
        data: data
            .and_then(Value::as_str)
            .ok_or(Fail("aistudio_http_media_base64_invalid"))?,
    })
}

/// Only `data:<mime>;base64,<payload>` URIs; remote or local references are refused.
fn data_part(uri: &Value) -> Result<Inline<'_>, Fail> {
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
    Ok(Inline { mime, data })
}

/// Borrow media directly from every accepted shape. Names are metadata, never paths.
fn input_media(part: &Value) -> Result<Inline<'_>, Fail> {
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
            return inline(Some(mime), audio.get("data"));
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
        return inline(
            data.get("mime_type").and_then(Value::as_str),
            data.get("data"),
        );
    }
    if let Some(file) = part.get("file_data").filter(|v| truthy(v)) {
        fields(part, &["file_data"])?;
        let file = fields(file, &["mime_type", "file_uri"])?;
        return data_part(file.get("file_uri").unwrap_or(&Value::Null));
    }
    if !part.as_object().is_some_and(|map| map.len() == 1) {
        return Err(Fail("aistudio_http_parts_invalid"));
    }
    if let Some(file) = part.get("fileData") {
        fields(file, &["fileUri", "mimeType"])?;
        // The data URI is authoritative; never guess a type from a URL suffix.
        return data_part(file.get("fileUri").unwrap_or(&Value::Null));
    }
    let unsupported = || Fail("aistudio_http_media_type_unsupported");
    let media = part.get("inlineData").ok_or_else(unsupported)?;
    let media = fields(media, &["mimeType", "data"]).map_err(|_| unsupported())?;
    inline(
        media.get("mimeType").and_then(Value::as_str),
        media.get("data"),
    )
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
            let text = part.get("text").and_then(Value::as_str);
            if !text_only {
                budget.admit_content(text)?;
            }
            if let Some(text) = text {
                fields(part, &["text"])?;
                return Ok(json!([null, text]));
            }
            if text_only {
                return Err(Fail("aistudio_http_system_text_only"));
            }
            let Inline { mime, data } = input_media(part)?;
            if !INPUT_MIMES.contains(&mime) {
                return Err(Fail("aistudio_http_media_type_unsupported"));
            }
            budget.parts += 1;
            if budget.parts > MEDIA_PART_LIMIT {
                return Err(Fail("aistudio_http_media_limit"));
            }
            budget.bytes += decode_media(data, MEDIA_INPUT_LIMIT - budget.bytes)?.len();
            Ok(json!([null, null, [mime, data]]))
        })
        .collect()
}
