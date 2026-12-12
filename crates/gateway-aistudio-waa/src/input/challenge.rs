//! Waa/Create response parsing (port of upstream `challenge.go`).

use base64::alphabet;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig};
use base64::engine::DecodePaddingMode;
use base64::Engine as _;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Go's `base64.StdEncoding`: padded standard alphabet that tolerates
/// non-zero trailing bits (Go only rejects them in `.Strict()` mode).
const GO_STD_ENCODING: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::RequireCanonical),
);

/// Client interpreter inputs returned by Waa/Create.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Challenge {
    pub message_id: String,
    pub interpreter_javascript: String,
    pub interpreter_url: String,
    pub interpreter_hash: String,
    pub program: String,
    pub global_name: String,
    pub client_experiments_state_blob: String,
}

impl Challenge {
    /// Parses raw JSON bytes (Go `ParseChallenge`).
    #[allow(dead_code)]
    pub fn parse(raw: &[u8]) -> Result<Challenge, String> {
        let outer: Value = serde_json::from_slice(raw)
            .map_err(|error| format!("解析 Waa/Create 响应: {error}"))?;
        Self::from_value(&outer)
    }

    /// Parses an already decoded response. Field 1 holds the obfuscated
    /// challenge; when it is empty the plain challenge in field 0 is used.
    pub fn from_value(outer: &Value) -> Result<Challenge, String> {
        let outer = json_array(outer).map_err(|error| format!("解析 Waa/Create 响应: {error}"))?;
        let encoded = outer.get(1).map(decode_string).unwrap_or_default();
        let fields = if !encoded.is_empty() {
            deobfuscate(encoded)?
        } else {
            match outer.first().map(json_array) {
                Some(Ok(fields)) if !fields.is_empty() => fields.to_vec(),
                _ => return Err("Waa/Create 响应缺少 challenge".into()),
            }
        };
        if fields.len() < 8 {
            return Err(format!("Waa/Create challenge 字段不足: {}", fields.len()));
        }
        let mut challenge = Challenge {
            message_id: decode_string(&fields[0]).into(),
            interpreter_javascript: decode_first_string(&fields[1]).into(),
            interpreter_hash: decode_string(&fields[3]).into(),
            program: decode_string(&fields[4]).into(),
            global_name: decode_string(&fields[5]).into(),
            client_experiments_state_blob: decode_string(&fields[7]).into(),
            ..Challenge::default()
        };
        let path = decode_first_string(&fields[2]);
        if !path.is_empty() {
            challenge.interpreter_url =
                format!("https:{}", path.strip_prefix("https:").unwrap_or(path));
        }
        if challenge.interpreter_hash.is_empty()
            || challenge.program.is_empty()
            || challenge.global_name.is_empty()
        {
            return Err("Waa/Create challenge 缺少解释器标识或程序".into());
        }
        Ok(challenge)
    }
}

/// Decodes the base64 field and adds 97 to every byte (wrapping, as Go's byte
/// arithmetic does) to recover the JSON field list.
fn deobfuscate(encoded: &str) -> Result<Vec<Value>, String> {
    // Go's decoder skips CR and LF anywhere in the input.
    let cleaned: Vec<u8> = encoded
        .bytes()
        .filter(|byte| *byte != b'\r' && *byte != b'\n')
        .collect();
    let mut decoded = GO_STD_ENCODING
        .decode(cleaned)
        .map_err(|error| format!("解码 Waa/Create challenge: {error}"))?;
    for byte in &mut decoded {
        *byte = byte.wrapping_add(97);
    }
    let value: Value = serde_json::from_slice(&decoded)
        .map_err(|error| format!("解析 Waa/Create challenge: {error}"))?;
    json_array(&value)
        .map(<[Value]>::to_vec)
        .map_err(|error| format!("解析 Waa/Create challenge: {error}"))
}

/// Go `json.Unmarshal` into `[]json.RawMessage`: null is an empty list.
fn json_array(value: &Value) -> Result<&[Value], &'static str> {
    match value {
        Value::Null => Ok(&[]),
        Value::Array(items) => Ok(items),
        _ => Err("JSON 值不是数组"),
    }
}

fn decode_string(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn decode_first_string(value: &Value) -> &str {
    let Value::Array(items) = value else {
        return "";
    };
    items
        .iter()
        .map(decode_string)
        .find(|text| !text.is_empty())
        .unwrap_or_default()
}

/// SHA-256 of the interpreter source as unpadded base64url (Go `InterpreterHash`).
pub fn interpreter_hash(source: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(source))
}
