//! Interactions responses are ordered steps. Never infer layers from choices,
//! candidates, thought images, arbitrary URLs or an unconfirmed upstream model.

use super::{
    raster::{Budget, Raster},
    stop, Expected, Operation, MIB, MODEL, PNG,
};
use crate::error::GatewayError;
use serde::de::{Error, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::marker::PhantomData;

#[derive(Deserialize)]
struct Interaction<'a> {
    object: &'a str,
    status: &'a str,
    model: &'a str,
    #[serde(borrow, deserialize_with = "bounded")]
    steps: Vec<Step<'a>>,
    error: Option<IgnoredAny>,
    candidates: Option<IgnoredAny>,
    choices: Option<IgnoredAny>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Step<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(borrow, default, deserialize_with = "bounded")]
    content: Vec<Block<'a>>,
}

#[derive(Deserialize)]
struct Block<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    mime_type: Option<&'a str>,
    data: Option<&'a str>,
    uri: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct Usage {
    total_input_tokens: Option<u32>,
    total_output_tokens: Option<u32>,
    total_thought_tokens: Option<u32>,
    total_tokens: Option<u32>,
}

fn bounded<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    struct Elements<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Elements<T> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("at most 64 interaction elements")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            while let Some(item) = seq.next_element()? {
                if items.len() >= 64 {
                    return Err(A::Error::custom("too many interaction elements"));
                }
                items.push(item);
            }
            Ok(items)
        }
    }
    d.deserialize_seq(Elements(PhantomData))
}

fn malformed() -> GatewayError {
    let mut error = stop(
        GatewayError::server_error("Gemini returned an invalid image interaction.")
            .with_code("invalid_gemini_image_interaction"),
    );
    error.http_status = Some(502);
    error
}

pub(crate) fn parse(text: &str, mut expected: Expected) -> Result<Value, GatewayError> {
    let value: Interaction = serde_json::from_str(text).map_err(|_| malformed())?;
    if value.object != "interaction"
        || value.status != "completed"
        || value.model != MODEL
        || value.error.is_some()
        || value.candidates.is_some()
        || value.choices.is_some()
    {
        return Err(malformed());
    }
    let mut output = vec![];
    let mut budget = Budget::new(32 * MIB);
    let layered = matches!(
        expected.operation,
        Operation::Layers | Operation::ExtractAndFill
    );
    let mut count = 0;
    let mut object: Option<Raster> = None;
    let inputs = expected.digests.len();
    for step in value.steps {
        match step.kind {
            "thought" => continue,
            "model_output" => (),
            _ => return Err(malformed()),
        }
        for block in step.content {
            if block.kind == "text" {
                continue;
            }
            let index = count;
            if block.kind != "image"
                || block.mime_type != Some(PNG)
                || block.uri.is_some()
                || index >= 6
                || (!layered && index != 0)
            {
                return Err(malformed());
            }
            let encoded = block.data.ok_or_else(malformed)?;
            let raster = budget.decode(encoded).ok_or_else(malformed)?;
            // Validate and hash the exact pixels that will leave Gateway.
            // Transparent padding must not make an opaque object qualify.
            let raster = if let Some(grid) = expected.grid {
                raster.unpad(grid).ok_or_else(malformed)?
            } else {
                raster
            };
            // Google defines layer 0 as the filled background and the remaining
            // model_output image blocks as registered foregrounds in z-order.
            let role = match (expected.operation, index) {
                (Operation::Layers | Operation::ExtractAndFill, 0) => "background",
                (Operation::Layers | Operation::ExtractAndFill, _) => "foreground",
                (Operation::Extract, _) => "object",
                _ => "edited",
            };
            if !raster.valid_for(role) {
                return Err(malformed());
            }
            let digest = raster.digest();
            if expected.digests.contains(&digest) {
                return Err(malformed());
            }
            expected.digests.push(digest);
            count += 1;
            if expected.operation == Operation::ExtractAndFill && index > 0 {
                if let Some(base) = &mut object {
                    base.overlay(raster);
                } else {
                    object = Some(raster);
                }
                continue;
            }
            let mut item = json!({"role":role, "order":index,"offset_x":0,"offset_y":0,
                "mime_type":PNG});
            item["b64_json"] = Value::String(if expected.grid.is_some_and(super::Grid::padded) {
                raster.encode_png().ok_or_else(malformed)?
            } else {
                encoded.to_owned()
            });
            output.push(item);
        }
    }
    if count == 0 || (layered && count < 3) {
        return Err(malformed());
    }
    if expected.operation == Operation::ExtractAndFill {
        // Never accept a native two-image result. Only publish the derived
        // object after validating the complete 3–6 layer decomposition.
        let object = object.ok_or_else(malformed)?;
        if !object.valid_for("object") || expected.digests[..inputs].contains(&object.digest()) {
            return Err(malformed());
        }
        let mut item = json!({"role":"object","order":1,"offset_x":0,"offset_y":0,"mime_type":PNG});
        item["b64_json"] = Value::String(object.encode_png().ok_or_else(malformed)?);
        output.push(item);
    }
    let mut body = json!({"model":value.model, "image_operation":expected.operation});
    body["data"] = Value::Array(output);
    if let Some(Usage {
        total_input_tokens: Some(prompt),
        total_output_tokens: Some(output),
        total_tokens: Some(total),
        total_thought_tokens: thought,
    }) = value.usage
    {
        let completion = output
            .checked_add(thought.unwrap_or(0))
            .ok_or_else(malformed)?;
        if prompt.checked_add(completion).is_none_or(|sum| sum > total) {
            return Err(malformed());
        }
        body["usage"] =
            json!({"prompt_tokens":prompt,"completion_tokens":completion,"total_tokens":total});
        if let Some(reasoning) = thought {
            body["usage"]["completion_tokens_details"] = json!({"reasoning_tokens":reasoning});
        }
    }
    Ok(body)
}
