//! Dots-only projections for known Responses client options, never raw metadata forwarding.
use super::{namespace::only_keys, unsupported_detail};
use crate::{error::GatewayError, protocol::canonical::CanonicalRelayRequest};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(super) fn telemetry(req: &CanonicalRelayRequest, enabled: bool) -> Result<(), GatewayError> {
    let values = |key| {
        [req.raw_body.get(key), req.extra.get(key)]
            .into_iter()
            .flatten()
    };
    if values("include").any(|v| {
        !v.as_array().is_some_and(|items| {
            items.is_empty()
                || (enabled
                    && items.len() <= 2
                    && (items.len() != 2 || items[0] != items[1])
                    && items.iter().all(|item| {
                        item == "reasoning.encrypted_content" || item == super::web_search::INCLUDE
                    }))
        })
    }) {
        return Err(unsupported_detail("Unsupported `include` expansion."));
    }
    if values("prompt_cache_key")
        .any(|v| !enabled || !v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 256))
    {
        return Err(unsupported_detail(
            "Invalid or unsupported `prompt_cache_key`.",
        ));
    }
    if values("client_metadata").any(|v| {
        !enabled
            || !v.as_object().is_some_and(|fields| {
                fields.len() <= 32
                    && fields.iter().all(|(k, v)| {
                        !k.is_empty()
                            && k.len() <= 128
                            && v.as_str().is_some_and(|s| s.len() <= 8192)
                    })
            })
    }) {
        return Err(unsupported_detail(
            "Invalid or unsupported `client_metadata`.",
        ));
    }
    // The live ASB thread supplies reasoning continuity. These compatibility
    // options do not send trace identifiers, implement caching or mint encrypted content.
    Ok(())
}

pub(super) fn verbosity(
    req: &CanonicalRelayRequest,
    enabled: bool,
) -> Result<Option<&'static str>, GatewayError> {
    let Some(value) = req.raw_body.pointer("/text/verbosity") else {
        return Ok(None);
    };
    let hint = match (enabled, value.as_str()) {
        (true, Some("low")) => "Keep the final answer concise.",
        (true, Some("medium")) => "Use a moderate level of detail in the final answer.",
        (true, Some("high")) => "Provide a detailed final answer where appropriate.",
        _ => {
            return Err(unsupported_detail(
                "Invalid or unsupported `text.verbosity`.",
            ))
        }
    };
    Ok(Some(hint))
}

#[derive(Clone, Copy, Eq, Hash, PartialEq, Serialize)]
pub(crate) enum CustomInput {
    Text,
    CodexExec,
}

const CODEX_EXEC_GRAMMAR: &str = "8eead048e20069c17fcd0b6fe5ee9ed29364868723f8e08889de146a2b4b7a8e";

impl CustomInput {
    pub(super) fn parse(namespace: Option<&str>, tool: &Value) -> Result<Self, GatewayError> {
        let invalid = || unsupported_detail("Invalid or unsupported custom tool definition.");
        if !only_keys(
            tool,
            &["type", "name", "description", "format", "defer_loading"],
        ) || tool.get("description").is_some_and(|v| !v.is_string())
            || tool.get("defer_loading").is_some_and(|v| v != false)
        {
            return Err(invalid());
        }
        let Some(format) = tool.get("format") else {
            return Ok(Self::Text);
        };
        if only_keys(format, &["type"]) && format["type"] == "text" {
            return Ok(Self::Text);
        }
        if namespace == Some("functions")
            && tool["name"] == "exec"
            && only_keys(format, &["type", "syntax", "definition"])
            && format["type"] == "grammar"
            && format["syntax"] == "lark"
            && format["definition"].as_str().is_some_and(|definition| {
                definition.len() <= 4096
                    && format!("{:x}", Sha256::digest(definition.as_bytes())) == CODEX_EXEC_GRAMMAR
            })
        {
            return Ok(Self::CodexExec);
        }
        Err(invalid())
    }

    pub(super) fn schema(self) -> Value {
        let mut input = json!({"type":"string","description":"The exact raw client tool input, not a quoted JSON value."});
        if self == Self::CodexExec {
            input["minLength"] = json!(1);
        }
        json!({"type":"object","properties":{"input":input},"required":["input"],
            "additionalProperties":false})
    }

    pub(crate) fn decode(self, value: &Value) -> Option<String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Envelope {
            input: String,
        }
        let Envelope { input } = match value {
            Value::String(json) if json.len() <= 2 * 1024 * 1024 => {
                serde_json::from_str(json).ok()?
            }
            Value::Object(object) if object.len() == 1 => {
                let input = object.get("input")?.as_str()?;
                if input.len() > 256 * 1024 {
                    return None;
                }
                Envelope {
                    input: input.into(),
                }
            }
            _ => return None,
        };
        // The fingerprinted grammar's plain_source is SOURCE = /[\s\S]+/.
        // No other Lark definition is interpreted or approximated here.
        (input.len() <= 256 * 1024 && (self == Self::Text || !input.is_empty())).then_some(input)
    }
}
