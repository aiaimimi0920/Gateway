//! Gemini API v1beta Interactions: native image edits, not generateContent candidates.
//! https://ai.google.dev/gemini-api/docs/image-generation

mod raster;
mod response;
#[cfg(test)]
mod tests;

use crate::error::{FallbackHint, GatewayError};
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind};
use crate::routing::candidate::{ProviderAccountPayload, ProviderExecutionMode};
use raster::Budget;
use serde::Deserialize;
use serde_json::{json, Value};

pub(crate) use response::parse;
pub(crate) const MODEL: &str = "gemini-nano-banana-3";
const MIB: usize = 1024 * 1024;
const PNG: &str = "image/png";

pub(crate) fn accepts(payload: &ProviderAccountPayload) -> bool {
    matches!(
        payload.adapter.as_str(),
        "gemini_api_compatible" | "gemini_api_modular_compatible"
    ) && payload.base_url.trim_end_matches('/')
        == crate::protocol::gemini_canvas::GEMINI_CANVAS_DEFAULT_API_BASE_URL
        && payload.discovered_protocols.is_empty()
        && payload.resolve_execution_mode(EndpointKind::ImagesEdits)
            == ProviderExecutionMode::DirectHttp
        && payload
            .extra_body
            .as_ref()
            .is_none_or(|body| body.is_empty())
        && payload.auth_mode.is_none()
        && payload.session_auth.is_none()
        && !payload
            .headers
            .keys()
            .any(|key| key.eq_ignore_ascii_case("x-goog-api-key"))
        && payload
            .auth_header_name
            .as_deref()
            .is_none_or(|v| v.eq_ignore_ascii_case("x-goog-api-key"))
}

fn valid_image_count(body: &Value) -> bool {
    body["images"]
        .as_array()
        .is_some_and(|v| (1..=5).contains(&v.len()))
}

pub(crate) fn stop(mut error: GatewayError) -> GatewayError {
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: "A Gemini image edit must not be replayed or moved to another account.".into(),
    };
    error
}

pub(crate) fn invalid() -> GatewayError {
    stop(
        GatewayError::bad_request(
            "Unsupported Gemini image edit model, prompt, PNG input or control.",
        )
        .with_code("invalid_gemini_image_edit"),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Upload {
    mime_type: String,
    base64: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    model: String,
    #[serde(default = "default_b64_json")]
    response_format: String,
    prompt: String,
    images: Vec<Upload>,
    #[serde(default)]
    mask: Option<Upload>,
    #[serde(default)]
    background: Option<String>,
    #[serde(default)]
    image_size: Option<String>,
    #[serde(default)]
    aspect_ratio: Option<String>,
}

fn default_b64_json() -> String {
    "b64_json".to_string()
}

#[cfg_attr(test, derive(Clone))]
pub(crate) struct Expected {
    transparent_background: bool,
    digests: Vec<[u8; 32]>,
}

pub(crate) fn validate(req: &CanonicalRelayRequest, model: &str) -> Result<Input, GatewayError> {
    // Validate the list size before copying any inline data to the decode worker.
    if model != MODEL
        || req.requested_model.as_deref() != Some(MODEL)
        || req.stream
        || req.endpoint_kind != EndpointKind::ImagesEdits
        || crate::protocol::images_ingress::lossy_multipart()
        || !valid_image_count(&req.raw_body)
        || req.extra.keys().any(|key| key != "gateway_auto_cache")
    {
        return Err(invalid());
    }
    let input = Input::deserialize(&req.raw_body).map_err(|_| invalid())?;
    if input.model != MODEL
        || input.response_format != "b64_json"
        || input.prompt.trim().is_empty()
        || input.prompt.len() > 4096
        || input.prompt.contains('\0')
        || !matches!(
            input.background.as_deref(),
            None | Some("transparent" | "opaque")
        )
        || !matches!(input.image_size.as_deref(), None | Some("1K" | "2K" | "4K"))
        || !matches!(
            input.aspect_ratio.as_deref(),
            None | Some(
                "1:1"
                    | "1:4"
                    | "1:8"
                    | "2:3"
                    | "3:2"
                    | "3:4"
                    | "4:1"
                    | "4:3"
                    | "4:5"
                    | "5:4"
                    | "8:1"
                    | "9:16"
                    | "16:9"
                    | "21:9"
            )
        )
    {
        return Err(invalid());
    }
    Ok(input)
}

impl Input {
    pub(crate) fn encode(self) -> Result<(Vec<u8>, Expected), GatewayError> {
        let mut budget = Budget::new(24 * MIB);
        let mut blocks = Vec::new();
        let mut digests = Vec::new();
        let mut canvas = None;
        let mut remaining = 24 * MIB;
        for (index, image) in self.images.into_iter().enumerate() {
            if image.mime_type != PNG {
                return Err(invalid());
            }
            let raster = budget.decode(&image.base64).ok_or_else(invalid)?;
            digests.push(raster.digest());
            if index == 0 {
                canvas = Some(raster.dimensions());
            }
            let mut block = json!({"type":"image","mime_type":PNG});
            block["data"] = Value::String(raster.encode_png(&mut remaining).ok_or_else(invalid)?);
            if index == 0 && self.mask.is_some() {
                block["annotations"] =
                    json!([{"type":"image_metadata","reference_type":"base_image"}]);
            }
            blocks.push(block);
        }
        if let Some(mask) = self.mask {
            if mask.mime_type != PNG {
                return Err(invalid());
            }
            let raster = budget.decode(&mask.base64).ok_or_else(invalid)?;
            digests.push(raster.digest());
            let (data, digest) = raster
                .mask(canvas.ok_or_else(invalid)?, &mut remaining)
                .ok_or_else(invalid)?;
            digests.push(digest);
            let mut block = json!({"type":"image","mime_type":PNG,
                "annotations":[{"type":"image_metadata","reference_type":"mask"}]});
            block["data"] = Value::String(data);
            blocks.push(block);
        }
        let mut format = json!({"type":"image","mime_type":PNG});
        let transparent_background = self.background.as_deref() == Some("transparent");
        for (field, value) in [
            ("background", self.background),
            ("image_size", self.image_size),
            ("aspect_ratio", self.aspect_ratio),
        ] {
            if let Some(value) = value {
                format[field] = Value::String(value);
            }
        }
        blocks.push(json!({"type":"text","text":self.prompt}));
        let mut wire = json!({"model":MODEL, "store":false, "response_format":format});
        wire["input"] = Value::Array(blocks);
        let bytes = serde_json::to_vec(&wire).map_err(|_| invalid())?;
        Ok((
            bytes,
            Expected {
                transparent_background,
                digests,
            },
        ))
    }
}
