use super::*;
use crate::protocol::gemini_business::normalize_image_edits;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};

fn png(side: u32, color: u8, alpha: u8) -> String {
    let mut pixels = [color, 4, 5, 255].repeat((side * side) as usize);
    pixels[3] = alpha;
    let mut bytes = vec![];
    PngEncoder::new(&mut bytes)
        .write_image(&pixels, side, side, ExtendedColorType::Rgba8)
        .unwrap();
    STANDARD.encode(bytes)
}

fn edit(data: String) -> CanonicalRelayRequest {
    normalize_image_edits(json!({"model":MODEL, "prompt":" 移动图案\n",
        "response_format":"b64_json", "images":[{"mime_type":PNG,"base64":data}]}))
    .unwrap()
}

fn encode(req: &CanonicalRelayRequest) -> (Value, Expected) {
    let (bytes, expected) = validate(req, MODEL).unwrap().encode().unwrap();
    (serde_json::from_slice(&bytes).unwrap(), expected)
}

fn free_image(color: u8, alpha: u8) -> Value {
    json!({"type":"image","mime_type":PNG,"data":png(2,color,alpha)})
}

fn result(content: Vec<Value>) -> Value {
    json!({"object":"interaction","status":"completed","model":MODEL,
        "steps":[{"type":"thought"},{"type":"model_output","content":content}]})
}

#[test]
fn gemini_image_edits_keep_reference_order_and_disable_storage() {
    let mut req = edit(png(2, 1, 255));
    for color in [33, 22, 55, 66] {
        req.raw_body["images"]
            .as_array_mut()
            .unwrap()
            .push(json!({"mime_type":PNG,"base64":png(2,color,255)}));
    }
    let (wire, expected) = encode(&req);
    assert_eq!(wire["model"], MODEL);
    assert_eq!(wire["store"], false);
    assert_eq!(
        wire["response_format"],
        json!({"type":"image","mime_type":PNG})
    );
    for (index, color) in [1, 33, 22, 55, 66].into_iter().enumerate() {
        assert_eq!(wire["input"][index], free_image(color, 255));
    }
    assert_eq!(
        wire["input"][5],
        json!({"type":"text","text":" 移动图案\n"})
    );
    let body = result(vec![free_image(99, 255)]);
    let output = parse(&body.to_string(), expected.clone()).unwrap();
    assert_eq!(
        output,
        json!({"model":MODEL,"data":[{"mime_type":PNG,"b64_json":png(2,99,255),"order":0}]})
    );
    assert!(parse(&result(vec![free_image(66, 255)]).to_string(), expected).is_err());
    req.raw_body["images"]
        .as_array_mut()
        .unwrap()
        .push(json!({}));
    assert!(validate(&req, MODEL).is_err());
}

#[test]
fn gemini_image_edits_convert_transparent_selection_to_white_not_an_extra_reference() {
    let mut req = edit(png(16, 3, 255));
    req.raw_body["mask"] = json!({"mime_type":PNG,"base64":png(16,40,0)});
    let (wire, expected) = encode(&req);
    assert_eq!(
        wire["response_format"],
        json!({"type":"image","mime_type":PNG})
    );
    for (i, role) in ["base_image", "mask"].iter().enumerate() {
        assert_eq!(
            wire["input"][i]["annotations"],
            json!([{"type":"image_metadata","reference_type":role}])
        );
    }
    let bytes = STANDARD
        .decode(wire["input"][1]["data"].as_str().unwrap())
        .unwrap();
    let mask = image::load_from_memory(&bytes).unwrap().into_luma8();
    assert_eq!(mask.dimensions(), (16, 16));
    assert_eq!(mask.get_pixel(0, 0)[0], 255);
    assert_eq!(mask.as_raw().iter().filter(|v| **v != 0).count(), 1);
    assert_eq!(wire["input"][0]["data"], png(16, 3, 255));
    for i in [0, 1] {
        let reply = result(vec![wire["input"][i].clone()]);
        assert!(parse(&reply.to_string(), expected.clone()).is_err());
    }
    for invalid_mask in [png(16, 3, 255), png(16, 3, 42), png(17, 3, 0)] {
        req.raw_body["mask"]["base64"] = json!(invalid_mask);
        assert!(validate(&req, MODEL).unwrap().encode().is_err());
    }
}

#[test]
fn gemini_image_edits_default_only_omitted_response_format() {
    let mut req = edit(png(2, 1, 255));
    let explicit = encode(&req).0;
    req.raw_body
        .as_object_mut()
        .unwrap()
        .remove("response_format");
    assert_eq!(encode(&req).0, explicit);
    req.raw_body["response_format"] = Value::Null;
    assert!(validate(&req, MODEL).is_err());
}

#[test]
fn gemini_image_edits_require_exact_model_and_explicit_supported_semantics() {
    let req = edit(png(2, 1, 255));
    assert!(validate(&req, "nano-banana-pro").is_err());
    for (key, value) in [
        ("image_operation", json!("edit")),
        ("background", json!("auto")),
        ("image_size", json!("1k")),
        ("aspect_ratio", json!("5:1")),
        ("n", json!(1)),
        ("model", json!("other")),
        ("response_format", json!("url")),
        ("images", json!([])),
        ("prompt", json!("\0")),
        ("prompt", json!(" ")),
        ("prompt", json!("x".repeat(4097))),
    ] {
        let mut bad = req.clone();
        bad.raw_body[key] = value;
        let error = validate(&bad, MODEL).err().unwrap();
        assert_eq!(error.http_status, Some(400));
        assert!(!error.retryable);
        assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
    }
}

#[test]
fn gemini_image_edits_use_ordered_model_output_and_only_real_usage() {
    let (_, expected) = encode(&edit(png(2, 1, 255)));
    let mut reply = result(vec![]);
    reply["steps"] = json!([
        {"type":"thought","summary":[free_image(2,0)]},
        {"type":"processing_call","id":"media-1"},
        {"type":"processing_result","call_id":"media-1","content":[free_image(3,255)]},
        {"type":"model_output","content":[{"type":"text","text":"note"},free_image(3,255)]},
        {"type":"model_output","content":(4..9).map(|n|free_image(n,0)).collect::<Vec<_>>()},
    ]);
    reply["usage"] = json!({"total_input_tokens":7,"total_output_tokens":23,
        "total_thought_tokens":49,"total_tokens":79});
    let output = parse(&reply.to_string(), expected.clone()).unwrap();
    assert_eq!(output["usage"]["prompt_tokens"], 7);
    assert_eq!(output["usage"]["completion_tokens"], 72);
    assert_eq!(output["usage"]["total_tokens"], 79);
    assert_eq!(output["data"].as_array().unwrap().len(), 6);
    for i in 0..6 {
        assert_eq!(
            output["data"][i],
            json!({"order":i,"mime_type":PNG,"b64_json":png(2,i as u8+3, if i==0 {255}else{0})})
        );
    }
    reply["steps"][4]["content"]
        .as_array_mut()
        .unwrap()
        .push(free_image(9, 0));
    assert!(parse(&reply.to_string(), expected).is_err());
}

#[test]
fn gemini_image_edits_transparency_applies_to_every_image() {
    let mut req = edit(png(2, 1, 0));
    req.raw_body["background"] = json!("transparent");
    req.raw_body["image_size"] = json!("4K");
    req.raw_body["aspect_ratio"] = json!("1:8");
    let (wire, expected) = encode(&req);
    assert_eq!(
        wire["response_format"],
        json!({"type":"image","mime_type":PNG,"background":"transparent","image_size":"4K","aspect_ratio":"1:8"})
    );
    let bytes = STANDARD
        .decode(wire["input"][0]["data"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        image::load_from_memory(&bytes)
            .unwrap()
            .into_rgba8()
            .get_pixel(0, 0)
            .0,
        [0; 4]
    );
    assert!(parse(
        &result(vec![free_image(3, 0), free_image(4, 0)]).to_string(),
        expected.clone()
    )
    .is_ok());
    for invalid in [
        free_image(4, 255),
        free_image(3, 0),
        free_image(1, 0),
        json!({"type":"image","mime_type":PNG,"data":png(1,4,0)}),
    ] {
        assert!(parse(
            &result(vec![free_image(3, 0), invalid]).to_string(),
            expected.clone()
        )
        .is_err());
    }
}

#[test]
fn gemini_image_edits_escaped_inline_png_is_identical_to_plain_json() {
    let (_, expected) = encode(&edit(png(16, 1, 255)));
    let plain = result(vec![free_image(4, 0)]).to_string();
    let escaped = plain.replace("iVBOR", r"\u0069VBOR").replace('/', r"\/");
    assert_ne!(plain, escaped);
    let canonical = parse(&plain, expected.clone()).unwrap();
    assert_eq!(parse(&escaped, expected).unwrap(), canonical);
}

#[test]
fn gemini_image_edits_rejections_never_echo_provider_fields() {
    let (_, expected) = encode(&edit(png(16, 1, 255)));
    let mut reply = result(vec![free_image(4, 0)]);
    reply["usage"] = Value::Null;
    reply["steps"][1]["content"][0]["uri"] = Value::Null;
    for (path, value, reason) in [
        ("/steps/0/type", json!("private-tool"), "unexpected step"),
        (
            "/steps/1/content/0/mime_type",
            json!("private-type"),
            "non-PNG image type",
        ),
        (
            "/steps/1/content/0/uri",
            json!("https://private.invalid"),
            "image URI",
        ),
        (
            "/steps/1/content/0/data",
            Value::Null,
            "missing inline image",
        ),
        (
            "/usage",
            json!({"total_input_tokens":9,"total_output_tokens":9,"total_tokens":12}),
            "inconsistent usage",
        ),
    ] {
        let mut invalid = reply.clone();
        *invalid.pointer_mut(path).unwrap() = value;
        let error = parse(&invalid.to_string(), expected.clone()).unwrap_err();
        assert_eq!(
            error.message,
            format!("Gemini returned an invalid image interaction: {reason}.")
        );
        assert_eq!(error.http_status, Some(502));
        assert!(!error.retryable);
        assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
    }
}

#[test]
fn gemini_image_edits_reject_invalid_interactions() {
    let (_, expected) = encode(&edit(png(2, 1, 255)));
    for (key, value) in [
        ("model", json!("other")),
        ("status", json!("running")),
        ("object", json!("response")),
        ("error", json!({})),
        ("candidates", json!([])),
        ("choices", json!([])),
        ("steps", json!([])),
    ] {
        let mut reply = result(vec![free_image(2, 255)]);
        reply[key] = value;
        assert!(parse(&reply.to_string(), expected.clone()).is_err());
    }
}
