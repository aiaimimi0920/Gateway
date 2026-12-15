//! Completed output parts only; thought media never escape and PCM chunks merge in linear space.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Map, Value};

use super::parts::{media_bytes, OUTPUT_MEDIA_LIMIT};
use super::Fail;

const FRAME_LIMIT: usize = 16384;
const PART_LIMIT: usize = 16384;

enum Group {
    Text(String),
    Media { mime: String, bytes: Vec<u8> },
}

fn token(c: u8, extra: &[u8]) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || extra.contains(&c)
}

/// `image/{png,jpeg,webp}` or an audio type with optional `; key=value` parameters.
fn supported_mime(mime: &str) -> bool {
    if mime.len() > 128 {
        return false;
    }
    if matches!(mime, "image/png" | "image/jpeg" | "image/webp") {
        return true;
    }
    let mut pieces = mime.split(';');
    let base = pieces.next().unwrap_or_default();
    let audio = matches!(
        base,
        "audio/wav"
            | "audio/x-wav"
            | "audio/mpeg"
            | "audio/mp3"
            | "audio/ogg"
            | "audio/L16"
            | "audio/l16"
            | "audio/pcm"
    );
    audio
        && pieces.all(|param| {
            let param = param.trim_start_matches([' ', '\t', '\n', '\r']);
            param.split_once('=').is_some_and(|(key, value)| {
                !key.is_empty()
                    && !value.is_empty()
                    && key.bytes().all(|c| token(c, b""))
                    && value.bytes().all(|c| token(c, b"."))
            })
        })
}

fn is_pcm(mime: &str) -> bool {
    let lower = mime.to_ascii_lowercase();
    lower.starts_with("audio/l16") || lower.starts_with("audio/pcm")
}

fn usage(stats: &Value) -> Result<Option<Value>, Fail> {
    let invalid = || Fail("aistudio_http_response_invalid");
    let stats = stats.as_array().ok_or_else(invalid)?;
    let count = |index: usize| -> Result<Option<u64>, Fail> {
        let Some(value) = stats.get(index).filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        // JSON+protobuf numbers use JavaScript's safe integer range; 4.0 is a count too.
        let number = value
            .as_f64()
            .filter(|n| (0.0..=9_007_199_254_740_991.0).contains(n) && n.fract() == 0.0)
            .ok_or_else(invalid)?;
        Ok(Some(number as u64))
    };
    let cached = count(3)?;
    let thoughts = count(9)?;
    let (Some(prompt), Some(candidates), Some(total)) = (count(0)?, count(1)?, count(2)?) else {
        // Gemini canonical parsing would turn a missing primary count into a fabricated zero.
        return Ok(None);
    };
    let mut usage = json!({
        "promptTokenCount": prompt, "candidatesTokenCount": candidates, "totalTokenCount": total,
    });
    if let Some(value) = cached {
        usage["cachedContentTokenCount"] = Value::from(value);
    }
    if let Some(value) = thoughts {
        usage["thoughtsTokenCount"] = Value::from(value);
    }
    Ok(Some(usage))
}

#[derive(Default)]
struct Decoder {
    groups: Vec<Group>,
    bytes: usize,
    parts: usize,
}

impl Decoder {
    fn text(&mut self, text: &str) -> Result<(), Fail> {
        let next_bytes = self
            .bytes
            .checked_add(text.len())
            .filter(|&n| n <= OUTPUT_MEDIA_LIMIT)
            .ok_or(Fail("aistudio_http_response_limit"))?;
        self.bytes = next_bytes;
        match self.groups.last_mut() {
            Some(Group::Text(chunks)) => chunks.push_str(text),
            _ => self.groups.push(Group::Text(text.to_owned())),
        }
        Ok(())
    }

    fn part(&mut self, part: &Value) -> Result<(), Fail> {
        self.parts += 1;
        if self.parts > PART_LIMIT {
            return Err(Fail("aistudio_http_response_limit"));
        }
        if part.get(12).is_some_and(truthy) {
            return Ok(()); // Thought content never reaches the caller.
        }
        let text = part.get(1).and_then(Value::as_str);
        let transcript = part.get(22).and_then(|t| t.get(0)).and_then(Value::as_str);
        // Dedicated ASR repeats the transcript in metadata; never append it twice.
        let transcript = transcript.filter(|t| Some(*t) != text);
        for value in [text, transcript]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
        {
            self.text(value)?;
        }
        if let Some(media) = part.get(2).filter(|v| !v.is_null()) {
            let mime = media
                .get(0)
                .and_then(Value::as_str)
                .filter(|m| supported_mime(m));
            let mime = mime.ok_or(Fail("aistudio_http_response_media_unsupported"))?;
            let remaining = OUTPUT_MEDIA_LIMIT.saturating_sub(self.bytes);
            let data = media_bytes(media.get(1).unwrap_or(&Value::Null), remaining)?;
            self.bytes += data.len();
            match self.groups.last_mut() {
                Some(Group::Media { mime: last, bytes }) if is_pcm(mime) && last == mime => {
                    bytes.extend(data)
                }
                _ => self.groups.push(Group::Media {
                    mime: mime.to_owned(),
                    bytes: data,
                }),
            }
        }
        if self.bytes > OUTPUT_MEDIA_LIMIT {
            return Err(Fail("aistudio_http_response_limit"));
        }
        Ok(())
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

pub(super) fn decode_frames(root: &Value) -> Result<Value, Fail> {
    let invalid = || Fail("aistudio_http_response_invalid");
    let frames = root
        .get(0)
        .and_then(Value::as_array)
        .filter(|f| f.len() <= FRAME_LIMIT);
    let frames = frames.ok_or_else(invalid)?;
    let mut decoder = Decoder::default();
    let (mut finish, mut usage_metadata) = (None::<Value>, None);
    for frame in frames {
        let frame = frame.as_array().ok_or_else(invalid)?;
        if let Some(stats) = frame.get(2).filter(|v| !v.is_null()) {
            if let Some(parsed) = usage(stats)? {
                usage_metadata = Some(parsed);
            }
        }
        let Some(candidates) = frame
            .first()
            .and_then(Value::as_array)
            .filter(|c| !c.is_empty())
        else {
            continue;
        };
        if candidates.len() != 1 || finish.is_some() {
            return Err(invalid());
        }
        let candidate = &candidates[0];
        if let Some(content) = candidate.get(0).filter(|v| !v.is_null()) {
            let parts = content.get(0).and_then(Value::as_array);
            let parts = parts.filter(|_| content.get(1).and_then(Value::as_str) == Some("model"));
            for part in parts.ok_or_else(invalid)? {
                decoder.part(part)?;
            }
        }
        if let Some(reason) = candidate.get(1).filter(|v| !v.is_null()) {
            finish = Some(reason.clone());
        }
    }
    let finish = finish.ok_or(Fail("aistudio_http_response_incomplete"))?;
    let reason = match finish.as_f64() {
        Some(1.0) => "STOP",
        Some(2.0) => "MAX_TOKENS",
        _ => return Err(Fail("aistudio_http_response_blocked")),
    };
    let visible = decoder.groups.iter().any(|g| match g {
        Group::Text(text) => !text.trim().is_empty(),
        Group::Media { .. } => true,
    });
    if !visible {
        return Err(Fail("aistudio_http_response_blocked"));
    }
    let parts: Vec<Value> = decoder
        .groups
        .into_iter()
        .map(|group| match group {
            Group::Text(text) => {
                let mut part = json!({});
                part["text"] = Value::String(text);
                part
            }
            Group::Media { mime, bytes } => {
                let mut part = json!({"inlineData": {"mimeType": mime}});
                part["inlineData"]["data"] = Value::String(STANDARD.encode(bytes));
                part
            }
        })
        .collect();
    let mut out = Map::new();
    let mut candidate = json!({"content": {"role": "model"}, "finishReason": reason});
    candidate["content"]["parts"] = Value::Array(parts);
    out.insert("candidates".into(), Value::Array(vec![candidate]));
    if let Some(stats) = usage_metadata {
        out.insert("usageMetadata".into(), stats);
    }
    Ok(Value::Object(out))
}
