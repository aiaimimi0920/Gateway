//! Native strict JSON schema subset. No prompt fallback or schema rewriting.
use super::{unsupported, unsupported_detail};
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayRequest, EndpointKind},
};
use serde_json::Value;
use std::collections::HashSet;

pub(super) fn schema(
    req: &CanonicalRelayRequest,
    compat: bool,
) -> Result<Option<Value>, GatewayError> {
    let format = match req.endpoint_kind {
        EndpointKind::ChatCompletions => req.raw_body.get("response_format"),
        EndpointKind::Responses => {
            if let Some(text) = req.raw_body.get("text") {
                if !text.as_object().is_some_and(|o| {
                    !o.is_empty()
                        && o.keys()
                            .all(|key| key == "format" || (compat && key == "verbosity"))
                }) {
                    return Err(unsupported_detail("Invalid `text` output settings."));
                }
            }
            req.raw_body.pointer("/text/format")
        }
        _ => None,
    };
    let Some(format) = format else {
        return Ok(None);
    };
    if format["type"] == "text" && format.as_object().is_some_and(|o| o.len() == 1) {
        return Ok(None);
    }
    let inner = if req.endpoint_kind == EndpointKind::ChatCompletions {
        if !format.as_object().is_some_and(|o| {
            o.len() == 2 && o.contains_key("type") && o.contains_key("json_schema")
        }) {
            return Err(unsupported());
        }
        &format["json_schema"]
    } else {
        format
    };
    if format["type"] != "json_schema"
        || !inner.as_object().is_some_and(|o| {
            o.keys().all(|k| {
                matches!(k.as_str(), "name" | "description" | "strict" | "schema")
                    || (req.endpoint_kind == EndpointKind::Responses && k == "type")
            })
        })
        || inner["strict"] != true
        || !inner["name"].as_str().is_some_and(|v| {
            !v.is_empty()
                && v.len() <= 64
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        || inner.get("description").is_some_and(|v| !v.is_string())
    {
        return Err(unsupported());
    }
    let schema = &inner["schema"];
    if schema["type"] != "object"
        || serde_json::to_vec(schema).map_err(|_| unsupported())?.len() > 64 * 1024
    {
        return Err(unsupported());
    }
    // Wrapper name/description are API metadata. Only the unchanged schema is sent.
    validate(schema, 0)?;
    Ok(Some(schema.clone()))
}

fn validate(value: &Value, depth: usize) -> Result<(), GatewayError> {
    let object = value.as_object().ok_or_else(unsupported)?;
    if depth > 32
        || object.keys().any(|key| {
            !matches!(
                key.as_str(),
                "type"
                    | "description"
                    | "title"
                    | "properties"
                    | "required"
                    | "additionalProperties"
                    | "items"
                    | "enum"
                    | "anyOf"
            )
        })
    {
        return Err(unsupported());
    }
    for key in ["title", "description"] {
        if object.get(key).is_some_and(|v| !v.is_string()) {
            return Err(unsupported());
        }
    }
    let kind = value.get("type");
    let valid_type = |s: &str| {
        matches!(
            s,
            "object" | "array" | "string" | "number" | "integer" | "boolean" | "null"
        )
    };
    if kind.is_some_and(|t| {
        !(t.as_str().is_some_and(valid_type)
            || t.as_array().is_some_and(|a| {
                !a.is_empty()
                    && a.len() <= 7
                    && a.iter().all(|v| v.as_str().is_some_and(valid_type))
                    && a.iter()
                        .filter_map(Value::as_str)
                        .collect::<HashSet<_>>()
                        .len()
                        == a.len()
            }))
    }) {
        return Err(unsupported());
    }
    if let Some(variants) = value.get("anyOf") {
        let variants = variants
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= 32)
            .ok_or_else(unsupported)?;
        for variant in variants {
            validate(variant, depth + 1)?;
        }
    } else if kind.is_none() {
        return Err(unsupported());
    }
    let contains =
        |s| kind.is_some_and(|t| t == s || t.as_array().is_some_and(|a| a.iter().any(|v| v == s)));
    if contains("object") {
        let properties = value["properties"].as_object().ok_or_else(unsupported)?;
        let required = value["required"].as_array().ok_or_else(unsupported)?;
        let names = required
            .iter()
            .map(|v| v.as_str().ok_or_else(unsupported))
            .collect::<Result<HashSet<_>, _>>()?;
        if value["additionalProperties"] != false
            || names.len() != required.len()
            || names.len() != properties.len()
            || properties.keys().any(|k| !names.contains(k.as_str()))
        {
            return Err(unsupported());
        }
        for property in properties.values() {
            validate(property, depth + 1)?;
        }
    } else if ["properties", "required", "additionalProperties"]
        .iter()
        .any(|k| object.contains_key(*k))
    {
        return Err(unsupported());
    }
    if contains("array") {
        validate(&value["items"], depth + 1)?;
    } else if object.contains_key("items") {
        return Err(unsupported());
    }
    if let Some(variants) = value.get("enum") {
        if !variants.as_array().is_some_and(|a| {
            !a.is_empty() && a.len() <= 256 && a.iter().all(|v| !v.is_array() && !v.is_object())
        }) {
            return Err(unsupported());
        }
    }
    Ok(())
}
