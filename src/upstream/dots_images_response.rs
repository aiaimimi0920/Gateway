//! Validate generated image bytes and project only evidenced metadata and token usage.
use crate::protocol::canonical::TokenUsage;
#[cfg(feature = "line-dots-cloud-session-api")]
use crate::{error::GatewayError, protocol::dots};
#[cfg(feature = "line-dots-cloud-session-api")]
use base64::{engine::general_purpose::STANDARD, Engine};
#[cfg(feature = "line-dots-cloud-session-api")]
use serde_json::json;
use serde_json::Value;

#[cfg(feature = "line-dots-cloud-session-api")]
pub(super) fn invalid_response() -> GatewayError {
    let mut error = dots::stop(
        GatewayError::server_error("Dots images returned an invalid response.")
            .with_code("dots_images_invalid_response"),
    );
    error.http_status = Some(502);
    error
}

#[cfg(feature = "line-dots-cloud-session-api")]
pub(super) async fn parse(
    value: Value,
    model: &str,
    count: usize,
    requested_format: Option<&str>,
) -> Result<Value, GatewayError> {
    let object = value.as_object().ok_or_else(invalid_response)?;
    if object.get("error").is_some_and(|v| !v.is_null())
        || object.get("model").is_some_and(|v| v != model)
        || object.get("created").is_some_and(|v| v.as_u64().is_none())
        || object
            .get("size")
            .is_some_and(|v| !v.as_str().is_some_and(dots::images::valid_size))
    {
        return Err(invalid_response());
    }
    for (key, allowed) in [
        ("output_format", &["png", "jpeg", "webp"][..]),
        ("quality", &["low", "medium", "high", "auto"][..]),
        ("background", &["transparent", "opaque", "auto"][..]),
    ] {
        if object
            .get(key)
            .is_some_and(|v| !v.as_str().is_some_and(|v| allowed.contains(&v)))
        {
            return Err(invalid_response());
        }
    }
    let declared_format = value.get("output_format").and_then(Value::as_str);
    if requested_format
        .zip(declared_format)
        .is_some_and(|(a, b)| a != b)
    {
        return Err(invalid_response());
    }
    let data = value["data"]
        .as_array()
        .filter(|a| a.len() == count)
        .ok_or_else(invalid_response)?;
    let mut output = Vec::new();
    for image in data {
        let encoded = image["b64_json"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 24 * 1024 * 1024)
            .ok_or_else(invalid_response)?;
        let bytes = STANDARD.decode(encoded).map_err(|_| invalid_response())?;
        let (_, actual_mime, dimensions) =
            super::super::public_assets::image::validate_png_jpeg_webp(
                bytes,
                "application/octet-stream",
            )
            .await
            .map_err(|_| invalid_response())?;
        let actual_format = actual_mime
            .strip_prefix("image/")
            .expect("validated image MIME");
        if value
            .get("size")
            .and_then(Value::as_str)
            .filter(|v| *v != "auto")
            .is_some_and(|size| size != format!("{}x{}", dimensions.0, dimensions.1))
            || requested_format
                .or(declared_format)
                .is_some_and(|v| v != actual_format)
            || image.get("url").is_some()
            || ["revised_prompt", "generation_id"]
                .iter()
                .any(|k| image.get(*k).is_some_and(|v| !v.is_string()))
        {
            return Err(invalid_response());
        }
        let mut item = json!({"b64_json":encoded});
        for key in ["generation_id", "revised_prompt"] {
            if let Some(value) = image.get(key) {
                item[key] = value.clone();
            }
        }
        output.push(item);
    }
    let mut result = json!({"data":output});
    for key in [
        "created",
        "model",
        "output_format",
        "size",
        "quality",
        "background",
    ] {
        if let Some(value) = value.get(key) {
            result[key] = value.clone();
        }
    }
    if let Some(declaration) =
        crate::protocol::model_declaration::ModelDeclaration::from_body(&value)
    {
        result["__gateway_dots_model_declaration"] =
            serde_json::to_value(declaration).map_err(|_| invalid_response())?;
    }
    if let Some(projected) = project_usage(&value)? {
        result["usage"] = projected;
    }
    Ok(result)
}

#[cfg(feature = "line-dots-cloud-session-api")]
fn project_usage(value: &Value) -> Result<Option<Value>, GatewayError> {
    let Some(raw) = value.get("usage").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    if !raw.is_object()
        || ["input_tokens", "output_tokens", "total_tokens"]
            .iter()
            .any(|k| raw.get(*k).is_some_and(|v| v.as_u64().is_none()))
        || raw
            .get("input_tokens_details")
            .is_some_and(|v| !v.is_object())
        || raw
            .pointer("/input_tokens_details/cached_tokens")
            .is_some_and(|v| v.as_u64().is_none())
    {
        return Err(invalid_response());
    }
    if ["input_tokens", "output_tokens", "total_tokens"]
        .iter()
        .any(|k| raw.get(*k).is_none())
    {
        return Ok(None); // Partial usage is unknown, not zero or an estimate.
    }
    let usage = usage(value).ok_or_else(invalid_response)?;
    let mut result = json!({
        "input_tokens":usage.prompt_tokens,"output_tokens":usage.completion_tokens,
        "total_tokens":usage.total_tokens,
    });
    if let Some(cached) = usage.cache_read_input_tokens {
        result["input_tokens_details"] = json!({"cached_tokens":cached});
    }
    Ok(Some(result))
}

pub(crate) fn usage(value: &Value) -> Option<TokenUsage> {
    let raw = value.get("usage")?;
    let input = raw["input_tokens"].as_u64()?;
    let output = raw["output_tokens"].as_u64()?;
    let total = raw["total_tokens"].as_u64()?;
    let cached = match raw.pointer("/input_tokens_details/cached_tokens") {
        Some(value) => Some(value.as_u64()?),
        None => None,
    };
    if input.checked_add(output)? != total || cached.is_some_and(|n| n > input) {
        return None;
    }
    Some(TokenUsage {
        prompt_tokens: input,
        completion_tokens: output,
        total_tokens: total,
        cache_read_input_tokens: cached,
        cache_creation_input_tokens: None,
    })
}
