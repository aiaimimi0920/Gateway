//! Dots inline-only media admission; URLs are never fetched using account credentials.
use super::unsupported;
use crate::{
    error::GatewayError,
    protocol::canonical::{ContentPart, MessageRole},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

const MAX_IMAGE: usize = 1024 * 1024;
const MAX_TOTAL: usize = 2 * MAX_IMAGE;

pub(crate) fn data_url(raw: &str) -> Result<(String, Vec<u8>), GatewayError> {
    let (mime, encoded) = if let Some(data) = raw.strip_prefix("data:image/png;base64,") {
        ("image/png", data)
    } else if let Some(data) = raw.strip_prefix("data:image/jpeg;base64,") {
        ("image/jpeg", data)
    } else {
        return Err(unsupported());
    };
    if encoded.is_empty() || encoded.len() > MAX_IMAGE.div_ceil(3) * 4 {
        return Err(unsupported());
    }
    let bytes = STANDARD.decode(encoded).map_err(|_| unsupported())?;
    if bytes.is_empty()
        || bytes.len() > MAX_IMAGE
        || !(if mime == "image/png" {
            bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        } else {
            bytes.starts_with(b"\xff\xd8\xff")
        })
    {
        return Err(unsupported());
    }
    if mime == "image/png" {
        static_png(&bytes)?;
    }
    Ok((mime.into(), bytes))
}

// Reject animation and trailing polyglot data before the shared full decoder runs.
fn static_png(bytes: &[u8]) -> Result<(), GatewayError> {
    let mut offset = 8;
    while let Some(header) = bytes.get(offset..offset + 8) {
        let size = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        let kind = &header[4..];
        offset = offset
            .checked_add(size)
            .and_then(|v| v.checked_add(12))
            .filter(|v| *v <= bytes.len())
            .ok_or_else(unsupported)?;
        if matches!(kind, b"acTL" | b"fcTL" | b"fdAT") {
            return Err(unsupported());
        }
        if kind == b"IEND" {
            return if size == 0 && offset == bytes.len() {
                Ok(())
            } else {
                Err(unsupported())
            };
        }
    }
    Err(unsupported())
}

pub(crate) fn push_image(
    raw: &str,
    images: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), GatewayError> {
    if images.len() >= 4 {
        return Err(unsupported());
    }
    let image = data_url(raw)?;
    if image.1.len() + images.iter().map(|(_, bytes)| bytes.len()).sum::<usize>() > MAX_TOTAL {
        return Err(unsupported());
    }
    images.push(image);
    Ok(())
}

pub(super) fn parts(
    parts: &[ContentPart],
    role: MessageRole,
    images: &mut Vec<(String, Vec<u8>)>,
) -> Result<Vec<Value>, GatewayError> {
    if parts.len() > 128 {
        return Err(unsupported());
    }
    parts
        .iter()
        .map(|part| match part {
            ContentPart::Text { text } => Ok(if role == MessageRole::Tool {
                json!({"inputText":{"text":text}})
            } else {
                json!({"text":{"text":text}})
            }),
            ContentPart::ImageUrl { image_url, detail }
                if matches!(role, MessageRole::User | MessageRole::Tool)
                    && detail.as_deref().is_none_or(|v| v == "auto") =>
            {
                push_image(image_url, images)?;
                Ok(if role == MessageRole::Tool {
                    json!({"inputImage":{"imageUrl":image_url}})
                } else {
                    json!({"image":{"image":{"url":image_url}}})
                })
            }
            _ => Err(unsupported()),
        })
        .collect()
}

pub(super) fn history_projection(history: &[Value]) -> Vec<Value> {
    let mut output = history.to_vec();
    let mut image_index = 0;
    for message in &mut output {
        if let Some(parts) = message["content"].as_array_mut() {
            for part in parts {
                if part["type"] == "image_url" {
                    *part = json!({"type":"image","native_image_index":image_index});
                    image_index += 1;
                }
            }
        }
    }
    output
}
