//! Only native Chat may extend the shared lossless text/function boundary with images.
use super::{invalid, GatewayError};
use crate::protocol::canonical::{CanonicalRelayRequest, ContentPart, EndpointKind, MessageRole};
use crate::protocol::openai::text_tools_request;
use serde_json::Value;
use std::borrow::Cow;

/// Only native Chat can echo the original function arguments. Never restore a
/// policy-edited call or change the shared normalizer used by other providers.
pub(super) fn prepare(
    req: &CanonicalRelayRequest,
) -> Result<Cow<'_, CanonicalRelayRequest>, GatewayError> {
    let mut out = Cow::Borrowed(req);
    if req.endpoint_kind == EndpointKind::ChatCompletions {
        if let Some(raw_messages) = req.raw_body["messages"].as_array() {
            for (i, (raw, msg)) in raw_messages.iter().zip(&req.messages).enumerate() {
                let Some(calls) = raw["tool_calls"].as_array() else {
                    continue;
                };
                for (j, (wire, call)) in calls.iter().zip(&msg.tool_calls).enumerate() {
                    let Some(args) = wire["function"]["arguments"].as_str() else {
                        continue;
                    };
                    if call.arguments.as_deref() == Some(args) {
                        continue;
                    }
                    if raw_messages.len() != req.messages.len()
                        || calls.len() != msg.tool_calls.len()
                        || raw["role"] != "assistant"
                        || msg.role != MessageRole::Assistant
                        || wire["type"] != "function"
                        || call.call_type != "function"
                        || call
                            .id
                            .as_deref()
                            .filter(|s| !s.is_empty())
                            .is_none_or(|id| wire["id"] != id)
                        || call
                            .name
                            .as_deref()
                            .filter(|s| !s.is_empty())
                            .is_none_or(|name| wire["function"]["name"] != name)
                        || !args.contains('&')
                        || call.arguments.as_deref()
                            != Some(
                                crate::protocol::openai::decode_provider_tool_argument_entities(
                                    args,
                                )
                                .as_str(),
                            )
                        || !crate::protocol::unique_json::parse(args.as_bytes())
                            .is_ok_and(|v| v.is_object())
                    {
                        return Err(invalid());
                    }
                    out.to_mut().messages[i].tool_calls[j].arguments = Some(args.to_owned());
                }
            }
        }
    }
    validate(&out)?;
    Ok(out)
}

fn validate(req: &CanonicalRelayRequest) -> Result<(), GatewayError> {
    if req.endpoint_kind != EndpointKind::ChatCompletions {
        return text_tools_request::validate(req, invalid);
    }
    text_tools_request::validate_with_content(req, invalid, |role, part| {
        role == MessageRole::User && matches!(part, ContentPart::ImageUrl { .. })
    })?;
    // Chat normalization discards unknown image properties and defaults malformed URLs.
    // Reject those shapes instead of shipping a different image than the caller requested.
    let parts = req.raw_body["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|message| message["content"].as_array().into_iter().flatten());
    if parts
        .filter(|part| part["type"] == "image_url")
        .any(|part| !valid_image(part))
    {
        return Err(invalid());
    }
    Ok(())
}

fn valid_image(part: &Value) -> bool {
    let Some(image) = part["image_url"].as_object() else {
        return false;
    };
    part.as_object().is_some_and(|obj| obj.len() == 2)
        && image
            .keys()
            .all(|key| matches!(key.as_str(), "url" | "detail"))
        && image
            .get("detail")
            .is_none_or(|detail| matches!(detail.as_str(), Some("auto" | "low" | "high")))
        && image
            .get("url")
            .and_then(Value::as_str)
            .is_some_and(valid_image_url)
}

fn valid_image_url(value: &str) -> bool {
    // Leave format and model compatibility to Command Code; Gateway never fetches the image.
    if let Some(data) = value.strip_prefix("data:image/") {
        return data
            .split_once(";base64,")
            .is_some_and(|(format, encoded)| !format.is_empty() && !encoded.is_empty());
    }
    url::Url::parse(value).is_ok_and(|url| {
        matches!(url.scheme(), "https" | "http")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
    })
}
