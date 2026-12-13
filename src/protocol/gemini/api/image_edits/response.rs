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
use std::borrow::Cow;
use std::marker::PhantomData;

#[derive(Deserialize)]
struct Interaction<'a> {
    #[serde(borrow)]
    object: Cow<'a, str>,
    #[serde(borrow)]
    status: Cow<'a, str>,
    #[serde(borrow)]
    model: Cow<'a, str>,
    #[serde(borrow, deserialize_with = "bounded")]
    steps: Vec<Step<'a>>,
    error: Option<IgnoredAny>,
    candidates: Option<IgnoredAny>,
    choices: Option<IgnoredAny>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Step<'a> {
    #[serde(rename = "type", borrow)]
    kind: Cow<'a, str>,
    // Opaque until the step is identified. Never interpret intermediate media as output.
    #[serde(borrow)]
    content: Option<&'a serde_json::value::RawValue>,
}

#[derive(Deserialize)]
struct Content<'a>(#[serde(borrow, deserialize_with = "bounded")] Vec<Block<'a>>);

// JSON escapes (e.g. escaped Base64 slashes) require an owned string. Keep
// the normal path borrowed until the validated PNG is moved into the reply.
#[derive(Deserialize)]
struct WireString<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Deserialize)]
struct Block<'a> {
    #[serde(rename = "type", borrow)]
    kind: Cow<'a, str>,
    #[serde(borrow)]
    mime_type: Option<WireString<'a>>,
    #[serde(borrow)]
    data: Option<WireString<'a>>,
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

// Only static categories may reach the request audit, never provider text or pixels.
fn rejection(operation: Operation, reason: &'static str) -> GatewayError {
    let mut error = stop(
        GatewayError::server_error(format!(
            "Gemini returned an invalid image interaction: {operation:?}: {reason}."
        ))
        .with_code("invalid_gemini_image_interaction"),
    );
    error.http_status = Some(502);
    error
}

pub(crate) fn parse(text: &str, mut expected: Expected) -> Result<Value, GatewayError> {
    let operation = expected.operation;
    let rejected = |reason| rejection(operation, reason);
    let value: Interaction = serde_json::from_str(text).map_err(|err| {
        rejected(if err.is_data() {
            "interaction schema"
        } else {
            "invalid JSON"
        })
    })?;
    if value.object != "interaction" || value.model != MODEL {
        return Err(rejected("interaction identity"));
    }
    if value.status != "completed" || value.error.is_some() {
        return Err(rejected("interaction not completed"));
    }
    if value.candidates.is_some() || value.choices.is_some() {
        return Err(rejected("unexpected candidates"));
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
        match step.kind.as_ref() {
            // Interactions may contain server-initiated media analysis. These
            // steps are not candidates and never authorize a client tool call.
            "thought" | "processing_call" | "processing_result" => continue,
            "model_output" => (),
            _ => return Err(rejected("unexpected step")),
        }
        let content = step
            .content
            .ok_or_else(|| rejected("missing output content"))?;
        let Content(blocks) =
            serde_json::from_str(content.get()).map_err(|_| rejected("output content schema"))?;
        for block in blocks {
            if block.kind == "text" {
                continue;
            }
            let index = count;
            if block.kind != "image" {
                return Err(rejected("unexpected output block"));
            }
            if block.uri.is_some() {
                return Err(rejected("image URI"));
            }
            if block.mime_type.as_ref().map(|mime| mime.0.as_ref()) != Some(PNG) {
                return Err(rejected("non-PNG image type"));
            }
            if index >= 6 || (!layered && index != 0) {
                return Err(rejected("too many images"));
            }
            let WireString(encoded) = block.data.ok_or_else(|| rejected("missing inline image"))?;
            let raster = budget
                .decode(&encoded)
                .ok_or_else(|| rejected("PNG or budget"))?;
            // Validate and hash the exact pixels that will leave Gateway.
            // Transparent padding must not make an opaque object qualify.
            let raster = if let Some(grid) = expected.grid {
                raster
                    .unpad(grid)
                    .ok_or_else(|| rejected("canvas mismatch"))?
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
                return Err(rejected(match role {
                    "background" => "background not opaque",
                    "foreground" => "foreground alpha",
                    _ => "image alpha",
                }));
            }
            let digest = raster.digest();
            if expected.digests.contains(&digest) {
                return Err(rejected(if expected.digests[..inputs].contains(&digest) {
                    "input echoed"
                } else {
                    "duplicate image"
                }));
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
                raster
                    .encode_png()
                    .ok_or_else(|| rejected("cropped PNG encoding"))?
            } else {
                encoded.into_owned()
            });
            output.push(item);
        }
    }
    if count == 0 || (layered && count < 3) {
        return Err(rejected("insufficient images"));
    }
    if expected.operation == Operation::ExtractAndFill {
        // Never accept a native two-image result. Only publish the derived
        // object after validating the complete 3–6 layer decomposition.
        let object = object.ok_or_else(|| rejected("missing foreground"))?;
        if !object.valid_for("object") || expected.digests[..inputs].contains(&object.digest()) {
            return Err(rejected("invalid foreground composite"));
        }
        let mut item = json!({"role":"object","order":1,"offset_x":0,"offset_y":0,"mime_type":PNG});
        item["b64_json"] = Value::String(
            object
                .encode_png()
                .ok_or_else(|| rejected("composite PNG encoding"))?,
        );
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
            .ok_or_else(|| rejected("usage overflow"))?;
        if prompt.checked_add(completion).is_none_or(|sum| sum > total) {
            return Err(rejected("inconsistent usage"));
        }
        body["usage"] =
            json!({"prompt_tokens":prompt,"completion_tokens":completion,"total_tokens":total});
        if let Some(reasoning) = thought {
            body["usage"]["completion_tokens_details"] = json!({"reasoning_tokens":reasoning});
        }
    }
    Ok(body)
}
