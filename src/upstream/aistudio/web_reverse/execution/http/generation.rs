//! Playground generation slots; unimplemented native controls fail before any network request.
use serde_json::{json, Value};

use super::Fail;

const ASPECT_RATIOS: &[&str] = &[
    "1:1", "2:3", "3:2", "3:4", "4:3", "4:5", "5:4", "9:16", "16:9", "21:9",
];
const IMAGE_SIZES: &[&str] = &["512", "1K", "2K", "4K"];

/// Sparse positional array; JSON.stringify writes holes as null, so do we.
struct Slots(Vec<Value>);

impl Slots {
    fn set(&mut self, index: usize, value: Value) {
        if self.0.len() <= index {
            self.0.resize(index + 1, Value::Null);
        }
        self.0[index] = value;
    }
}

fn present(source: &Value, key: &str) -> Option<Value> {
    source.get(key).filter(|v| !v.is_null()).cloned()
}

fn invalid() -> Fail {
    Fail("aistudio_http_config_invalid")
}

fn modalities(source: &Value, slots: &mut Slots) -> Result<(bool, bool), Fail> {
    let Some(list) = present(source, "responseModalities") else {
        return Ok((false, false));
    };
    let list = list.as_array().cloned().ok_or_else(invalid)?;
    let names: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
    let has = |name| names.contains(&name);
    if list.is_empty()
        || list.len() > 3
        || names.len() != list.len()
        || names
            .iter()
            .any(|m| !["TEXT", "IMAGE", "AUDIO"].contains(m))
        || has("AUDIO") && list.len() != 1
    {
        return Err(invalid());
    }
    let mut codes = Vec::new();
    if has("AUDIO") {
        codes.push(json!(3));
    } else {
        if has("IMAGE") {
            codes.push(json!(2));
        }
        if has("TEXT") {
            codes.push(json!(1));
        }
    }
    slots.set(14, Value::Array(codes));
    Ok((has("IMAGE"), has("AUDIO")))
}

fn sampling(source: &Value, slots: &mut Slots) -> Result<(), Fail> {
    for (name, slot, maximum) in [
        ("temperature", 4, 2.0),
        ("topP", 5, 1.0),
        ("topK", 6, 100.0),
    ] {
        if let Some(value) = present(source, name) {
            let number = value
                .as_f64()
                .filter(|n| n.is_finite() && (0.0..=maximum).contains(n));
            number.ok_or_else(invalid)?;
            slots.set(slot, value);
        }
    }
    if let Some(stops) = present(source, "stopSequences") {
        let ok = stops.as_array().is_some_and(|list| {
            list.len() <= 16
                && list
                    .iter()
                    .all(|s| s.as_str().is_some_and(|s| s.encode_utf16().count() <= 256))
        });
        if !ok {
            return Err(invalid());
        }
        slots.set(1, stops);
    }
    if let Some(mime) = present(source, "responseMimeType") {
        if !matches!(mime.as_str(), Some("text/plain" | "application/json")) {
            return Err(invalid());
        }
        slots.set(7, mime);
    }
    Ok(())
}

fn image_config(source: &Value, image: bool, slots: &mut Slots) -> Result<(), Fail> {
    let Some(config) = source.get("imageConfig").filter(|v| truthy(v)) else {
        return Ok(());
    };
    let map = config.as_object().ok_or_else(invalid)?;
    let pick = |key: &str, allowed: &[&str]| match map.get(key) {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(Value::String(s)) if allowed.contains(&s.as_str()) => Ok(json!(s)),
        _ => Err(invalid()),
    };
    if !image || map.keys().any(|k| k != "aspectRatio" && k != "imageSize") {
        return Err(invalid());
    }
    slots.set(
        26,
        json!([
            pick("aspectRatio", ASPECT_RATIOS)?,
            pick("imageSize", IMAGE_SIZES)?
        ]),
    );
    Ok(())
}

fn speech_config(source: &Value, audio: bool, slots: &mut Slots) -> Result<(), Fail> {
    let Some(speech) = source.get("speechConfig").filter(|v| truthy(v)) else {
        return Ok(());
    };
    let voice = speech
        .pointer("/voiceConfig/prebuiltVoiceConfig/voiceName")
        .and_then(Value::as_str)
        .filter(|v| valid_voice(v));
    let only_voice = speech
        .as_object()
        .is_some_and(|m| m.keys().all(|k| k == "voiceConfig"));
    match voice {
        Some(voice) if audio && only_voice => {
            slots.set(15, json!([[[voice]]]));
            Ok(())
        }
        _ => Err(Fail("aistudio_http_speech_config_unsupported")),
    }
}

fn valid_voice(voice: &str) -> bool {
    let mut chars = voice.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && voice.len() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
}

pub(super) fn generation_config(source: Option<&Value>) -> Result<Value, Fail> {
    let empty = json!({});
    let source = match source {
        None | Some(Value::Null) => &empty,
        Some(value @ Value::Object(_)) => value,
        Some(_) => return Err(invalid()),
    };
    if present(source, "candidateCount").is_some_and(|n| n.as_f64() != Some(1.0)) {
        return Err(Fail("aistudio_http_option_unsupported"));
    }
    let mut slots = Slots(vec![Value::Null; 14]);
    let (image, audio) = modalities(source, &mut slots)?;
    let tokens = present(source, "maxOutputTokens").or((!audio).then(|| json!(8192)));
    if let Some(tokens) = tokens {
        // JSON numbers like 8192.0 are integers in JavaScript too.
        let count = tokens
            .as_f64()
            .filter(|n| n.fract() == 0.0 && (1.0..=32768.0).contains(n));
        let count = count.ok_or(Fail("aistudio_http_output_limit"))?;
        slots.set(3, json!(count as u64));
    }
    sampling(source, &mut slots)?;
    if present(source, "responseSchema").is_some()
        || present(source, "responseJsonSchema").is_some()
    {
        return Err(Fail("aistudio_http_option_unsupported"));
    }
    slots.set(13, if image { Value::Null } else { json!(1) });
    image_config(source, image, &mut slots)?;
    speech_config(source, audio, &mut slots)?;
    Ok(Value::Array(slots.0))
}
