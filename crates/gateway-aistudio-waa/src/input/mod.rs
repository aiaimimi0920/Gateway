//! Request envelope, Waa/Create challenge and host profile parsing.

pub mod challenge;
pub mod profile;

use serde_json::Value;

pub use challenge::{interpreter_hash, Challenge};
pub use profile::Profile;

/// Maximum input envelope size accepted by `run_proof` (`12 << 20`, matching `GatewayStudioRunV1`).
pub const MAX_INPUT_BYTES: usize = 12 << 20;

/// Validated input to a single proof run.
#[derive(Clone, Debug)]
pub struct ProofRequest {
    pub challenge: Challenge,
    pub interpreter: String,
    pub profile: Profile,
    pub prompt: String,
}

impl ProofRequest {
    /// Parses and validates `{ challenge, interpreter, profile, prompt }`, including
    /// verifying the SHA-256 base64url digest of `interpreter` against `challenge.interpreter_hash`.
    pub fn parse(raw: &[u8]) -> Result<Self, String> {
        if raw.is_empty() || raw.len() > MAX_INPUT_BYTES {
            return Err("输入大小超出允许范围".into());
        }
        let root: Value =
            serde_json::from_slice(raw).map_err(|error| format!("解析请求 JSON: {error}"))?;
        let object = root
            .as_object()
            .ok_or_else(|| "请求根值不是 JSON 对象".to_string())?;
        for key in object.keys() {
            if !matches!(
                key.as_str(),
                "challenge" | "interpreter" | "profile" | "prompt"
            ) {
                return Err(format!("未知请求字段: {key}"));
            }
        }
        let challenge_raw = object
            .get("challenge")
            .ok_or_else(|| "缺少 challenge".to_string())?;
        let interpreter = object
            .get("interpreter")
            .and_then(Value::as_str)
            .ok_or_else(|| "缺少 interpreter 字符串".to_string())?
            .to_owned();
        let profile_raw = object
            .get("profile")
            .ok_or_else(|| "缺少 profile".to_string())?;
        let prompt = object
            .get("prompt")
            .and_then(Value::as_str)
            .ok_or_else(|| "缺少 prompt 字符串".to_string())?
            .to_owned();
        let challenge = Challenge::from_value(challenge_raw)?;
        if interpreter_hash(interpreter.as_bytes()) != challenge.interpreter_hash {
            return Err("解释器摘要与 challenge 不匹配".into());
        }
        let profile = Profile::from_value(profile_raw)?;
        Ok(Self {
            challenge,
            interpreter,
            profile,
            prompt,
        })
    }
}
