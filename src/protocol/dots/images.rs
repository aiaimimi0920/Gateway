//! Codex image HTTP product, separate from ASB threads and never prompt emulation.
use super::{media, unsupported};
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayRequest, EndpointKind},
};
use serde_json::{json, Value};

pub(crate) struct Prepared {
    pub body: Value,
    pub images: Vec<(String, Vec<u8>)>,
    pub path: &'static str,
    pub count: usize,
}

pub(crate) fn selected(endpoint: EndpointKind) -> bool {
    matches!(
        endpoint,
        EndpointKind::ImagesGenerations | EndpointKind::ImagesEdits
    )
}

pub(crate) fn prepare(req: &CanonicalRelayRequest, model: &str) -> Result<Prepared, GatewayError> {
    let raw = req.raw_body.as_object().ok_or_else(unsupported)?;
    if !selected(req.endpoint_kind)
        || req.stream
        || crate::protocol::images_ingress::lossy_multipart()
        || !crate::protocol::model_declaration::is_valid_model_label(model)
        || raw.keys().any(|k| {
            !matches!(
                k.as_str(),
                "prompt"
                    | "model"
                    | "n"
                    | "size"
                    | "quality"
                    | "background"
                    | "output_format"
                    | "response_format"
                    | "images"
            )
        })
        || req.extra.keys().any(|k| k != "gateway_auto_cache")
        || raw.get("model").is_none_or(|v| !v.is_string())
        || raw.get("response_format").is_some_and(|v| v != "b64_json")
    {
        return Err(unsupported());
    }
    let prompt = raw
        .get("prompt")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty() && s.len() <= 64 * 1024)
        .ok_or_else(unsupported)?;
    let count = raw
        .get("n")
        .map_or(Some(1), Value::as_u64)
        .filter(|n| (1..=4).contains(n))
        .ok_or_else(unsupported)? as usize;
    let mut body = json!({"prompt":prompt,"model":model});
    if raw.contains_key("n") {
        body["n"] = json!(count);
    }
    if let Some(size) = raw.get("size") {
        let size = size
            .as_str()
            .filter(|s| valid_size(s))
            .ok_or_else(unsupported)?;
        body["size"] = json!(size);
    }
    for (key, allowed) in [
        ("quality", &["low", "medium", "high", "auto"][..]),
        ("background", &["transparent", "opaque", "auto"][..]),
        ("output_format", &["png", "jpeg", "webp"][..]),
    ] {
        if let Some(value) = raw.get(key) {
            if !value.as_str().is_some_and(|v| allowed.contains(&v)) {
                return Err(unsupported());
            }
            body[key] = value.clone();
        }
    }
    let mut images = Vec::new();
    let path = if req.endpoint_kind == EndpointKind::ImagesEdits {
        let values = raw
            .get("images")
            .and_then(Value::as_array)
            .filter(|v| !v.is_empty() && v.len() <= 4)
            .ok_or_else(unsupported)?;
        let mut wire = Vec::new();
        for value in values {
            let object = value.as_object().ok_or_else(unsupported)?;
            if object
                .keys()
                .any(|k| !matches!(k.as_str(), "mime_type" | "base64"))
                || object.len() != 2
            {
                return Err(unsupported());
            }
            let mime = value["mime_type"].as_str().ok_or_else(unsupported)?;
            let data = value["base64"].as_str().ok_or_else(unsupported)?;
            if data.len() > 1400000 {
                return Err(unsupported());
            }
            let url = format!("data:{mime};base64,{data}");
            media::push_image(&url, &mut images)?;
            wire.push(json!({"image_url":url}));
        }
        body["images"] = json!(wire);
        "/backend-api/codex/images/edits"
    } else {
        if raw.contains_key("images") {
            return Err(unsupported());
        }
        "/backend-api/codex/images/generations"
    };
    Ok(Prepared {
        body,
        images,
        path,
        count,
    })
}

pub(crate) fn valid_size(size: &str) -> bool {
    if size == "auto" {
        return true;
    }
    size.len() <= 64
        && size.split_once('x').is_some_and(|(width, height)| {
            [width, height].iter().all(|part| {
                !part.is_empty()
                    && part.bytes().all(|b| b.is_ascii_digit())
                    && part.parse::<u32>().is_ok_and(|n| n > 0)
            })
        })
}
