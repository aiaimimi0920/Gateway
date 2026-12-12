//! Gemini API v1beta Interactions: native image edits, not generateContent candidates.
//! https://ai.google.dev/gemini-api/docs/image-generation

mod grid;
mod raster;
mod response;
#[cfg(test)]
mod tests;

use crate::error::{FallbackHint, GatewayError};
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind};
use crate::routing::candidate::{ProviderAccountPayload, ProviderExecutionMode};
use grid::Grid;
use raster::Budget;
use serde::{Deserialize, Serialize};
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

/// Reject conflicting ownership or a missing/excessive input list before the
/// generic normalizer defaults a model or expands uploads into message parts.
pub(crate) fn normalize(body: Value) -> Result<CanonicalRelayRequest, GatewayError> {
    if body["model"] != MODEL || body.get("source").is_some() || !valid_image_count(&body) {
        return Err(invalid());
    }
    crate::protocol::gemini_business::normalize_image_edits(body)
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
            "Unsupported Gemini image edit model, operation, PNG input or control.",
        )
        .with_code("invalid_gemini_image_edit"),
    )
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Edit,
    Reference,
    Mask,
    Extract,
    Layers,
    ExtractAndFill,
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
    image_operation: Operation,
    response_format: String,
    prompt: String,
    images: Vec<Upload>,
    mask: Option<Upload>,
}

#[cfg_attr(test, derive(Clone))]
pub(crate) struct Expected {
    operation: Operation,
    grid: Option<Grid>,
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
    let valid_count = match input.image_operation {
        Operation::Reference => input.images.len() > 1,
        Operation::Mask => true,
        _ => input.images.len() == 1,
    };
    if !valid_count
        || input.model != MODEL
        || input.response_format != "b64_json"
        || input.prompt.trim().is_empty()
        || input.prompt.len() > 4096
        || input.prompt.contains('\0')
        || input.mask.is_some() != (input.image_operation == Operation::Mask)
        || req.raw_body.get("mask").is_some() != input.mask.is_some()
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
        let mut grid = None;
        for (index, image) in self.images.into_iter().enumerate() {
            if image.mime_type != PNG {
                return Err(invalid());
            }
            let raster = budget.decode(&image.base64).ok_or_else(invalid)?;
            digests.push(raster.digest());
            let mut block = json!({"type":"image","mime_type":PNG});
            let data = if index == 0
                && !matches!(self.image_operation, Operation::Edit | Operation::Reference)
            {
                let registration =
                    Grid::select(raster.dimensions(), self.image_operation).ok_or_else(invalid)?;
                grid = Some(registration);
                if registration.padded() {
                    raster.pad(registration).encode_png().ok_or_else(invalid)?
                } else {
                    image.base64
                }
            } else {
                image.base64
            };
            block["data"] = Value::String(data);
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
            let data = budget
                .mask(&mask.base64, grid.ok_or_else(invalid)?)
                .ok_or_else(invalid)?;
            blocks.push(json!({"type":"image","mime_type":PNG,"data":data,
                "annotations":[{"type":"image_metadata","reference_type":"mask"}]}));
        }
        let mut format = json!({"type":"image","mime_type":PNG});
        if let Some(grid) = grid {
            format["image_size"] = json!("1K");
            format["aspect_ratio"] = json!(grid.ratio);
        }
        let instruction = match self.image_operation {
            Operation::Layers => "Decompose into 3 to 6 registered full-canvas layers, in bottom-to-top order. First return the fully inpainted opaque background. Then return each foreground on a separate transparent PNG at its original coordinates and scale. Do not output alternatives.",
            Operation::ExtractAndFill => concat!(
                "Decompose this image into 3 to 6 registered full-canvas PNG layers in bottom-to-top order. ",
                "Separate ONLY the objects requested below. In layer 0, remove those objects, ",
                "inpaint their occluded areas and keep every other element in the opaque background. ",
                "Layers 1 onward must contain only the selected objects or their distinct parts, ",
                "on transparent PNGs at the original position and scale. No alternatives or duplicates."
            ),
            Operation::Extract => {
                format["background"] = json!("transparent");
                "Extract the requested object on one transparent full-canvas PNG at its original coordinates and scale."
            }
            Operation::Mask => "Edit only the white mask area of the base image. Preserve all black areas. Unmarked images are ordered references starting at 1.",
            Operation::Reference => "Edit the first image using the remaining images as references numbered in order starting at 1. Return one image.",
            Operation::Edit => "Edit the supplied image. Return one image.",
        };
        let registration = grid.filter(|g| g.padded()).map_or_else(String::new, |g| {
            let (x, y) = g.origin;
            let (w, h) = g.source;
            format!(" Keep the {w}x{h} content at ({x},{y}) in the full canvas. Ignore the white padding. Do not crop, shift or resize.")
        });
        blocks.push(
            json!({"type":"text","text":format!("{instruction}{registration}\n{}", self.prompt)}),
        );
        let mut wire = json!({"model":MODEL, "store":false, "response_format":format});
        wire["input"] = Value::Array(blocks);
        let bytes = serde_json::to_vec(&wire).map_err(|_| invalid())?;
        Ok((
            bytes,
            Expected {
                operation: self.image_operation,
                grid,
                digests,
            },
        ))
    }
}
