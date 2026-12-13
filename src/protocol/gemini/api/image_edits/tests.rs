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

fn edit(op: &str, data: String) -> CanonicalRelayRequest {
    normalize_image_edits(
        json!({"model":MODEL, "prompt":"移动图案", "image_operation":op,
        "response_format":"b64_json", "images":[{"mime_type":PNG,"base64":data}]}),
    )
    .unwrap()
}

fn encode(req: &CanonicalRelayRequest) -> (Value, Expected) {
    let (bytes, expected) = validate(req, MODEL).unwrap().encode().unwrap();
    (serde_json::from_slice(&bytes).unwrap(), expected)
}

fn free_image(color: u8, alpha: u8) -> Value {
    json!({"type":"image","mime_type":PNG,"data":png(2,color,alpha)})
}

// Registered replies occupy the real 1K canvas. A 16 × 16 square is
// centered at (504,504); the adapter must crop, never resize, each layer.
fn registered(pixels: image::RgbaImage) -> Value {
    let mut bytes = vec![];
    PngEncoder::new(&mut bytes)
        .write_image(&pixels, 1024, 1024, ExtendedColorType::Rgba8)
        .unwrap();
    json!({"type":"image","mime_type":PNG,"data":STANDARD.encode(bytes)})
}

fn image(color: u8, alpha: u8) -> Value {
    let mut pixels = image::RgbaImage::from_pixel(1024, 1024, image::Rgba([color, 4, 5, 255]));
    pixels.get_pixel_mut(504, 504)[3] = alpha;
    registered(pixels)
}

fn result(content: Vec<Value>) -> Value {
    json!({"object":"interaction","status":"completed","model":MODEL,
        "steps":[{"type":"thought"},{"type":"model_output","content":content}]})
}

#[test]
fn gemini_image_edits_keep_reference_order_and_disable_storage() {
    let mut req = edit("reference", png(2, 1, 255));
    for color in [33, 22] {
        req.raw_body["images"]
            .as_array_mut()
            .unwrap()
            .push(json!({"mime_type":PNG,"base64":png(2,color,255)}));
    }
    let (wire, expected) = encode(&req);
    assert_eq!(wire["model"], MODEL);
    assert_eq!(wire["store"], false);
    assert_eq!(wire["response_format"]["mime_type"], PNG);
    assert!(wire["response_format"].get("aspect_ratio").is_none());
    for (index, color) in [1, 33, 22].into_iter().enumerate() {
        assert_eq!(wire["input"][index], free_image(color, 255));
    }
    assert!(wire["input"][3]["text"]
        .as_str()
        .unwrap()
        .ends_with("移动图案"));
    let body = result(vec![free_image(99, 255)]);
    let output = parse(&body.to_string(), expected).unwrap();
    assert_eq!(output["image_operation"], "reference");
    assert_eq!(output["data"][0]["role"], "edited");
    assert!(output.get("usage").is_none());
}

#[test]
fn gemini_image_edits_convert_transparent_selection_to_white_not_an_extra_reference() {
    let mut req = edit("mask", png(512, 3, 255));
    req.raw_body["mask"] = json!({"mime_type":PNG,"base64":png(512,40,0)});
    let (wire, expected) = encode(&req);
    assert_eq!(wire["response_format"]["image_size"], "1K");
    assert_eq!(wire["response_format"]["aspect_ratio"], "1:1");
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
    assert_eq!(mask.dimensions(), (1024, 1024));
    assert_eq!(mask.get_pixel(256, 256)[0], 255);
    assert_eq!(mask.as_raw().iter().filter(|v| **v != 0).count(), 1);
    let bytes = STANDARD
        .decode(wire["input"][0]["data"].as_str().unwrap())
        .unwrap();
    let main = image::load_from_memory(&bytes).unwrap().into_rgba8();
    assert_eq!(main.dimensions(), mask.dimensions());
    for (x, y) in [(255, 256), (256, 255), (768, 767), (767, 768)] {
        assert_eq!(main.get_pixel(x, y).0, [255; 4]);
    }
    for (x, y) in [(256, 256), (767, 767)] {
        assert_eq!(main.get_pixel(x, y).0, [3, 4, 5, 255]);
    }
    // Neither an echo nor an unregistered crop is a valid provider edit.
    for data in [wire["input"][0]["data"].clone(), json!(png(512, 82, 255))] {
        let reply = result(vec![json!({"type":"image","mime_type":PNG,"data":data})]);
        assert!(parse(&reply.to_string(), expected.clone()).is_err());
    }
    let accepted = parse(&result(vec![image(19, 255)]).to_string(), expected).unwrap();
    assert_eq!(accepted["data"][0]["b64_json"], png(512, 19, 255));
    for invalid_mask in [png(512, 3, 255), png(512, 3, 42), png(513, 3, 0)] {
        req.raw_body["mask"]["base64"] = json!(invalid_mask);
        assert!(validate(&req, MODEL).unwrap().encode().is_err());
    }
}

#[test]
fn gemini_image_edits_require_exact_model_and_explicit_supported_semantics() {
    let mut req = edit("edit", png(2, 1, 255));
    assert!(validate(&req, "nano-banana-pro").is_err());
    for operation in ["reference", "mask", "unknown"] {
        req.raw_body["image_operation"] = json!(operation);
        let error = validate(&req, MODEL).err().unwrap();
        assert_eq!(error.http_status, Some(400));
        assert!(!error.retryable);
        assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
    }
    req.raw_body["image_operation"] = json!("edit");
    req.raw_body["n"] = json!(3);
    assert!(validate(&req, MODEL).is_err());
}

#[test]
fn gemini_image_edits_use_ordered_model_output_and_only_real_usage() {
    let (wire, expected) = encode(&edit("layers", png(16, 1, 255)));
    assert!(wire["response_format"].get("background").is_none());
    assert_eq!(wire["response_format"]["aspect_ratio"], "1:1");
    let mut response = result(vec![image(3, 255), image(4, 0), image(5, 0)]);
    response["usage"] = json!({"total_input_tokens":7,"total_output_tokens":23,
        "total_thought_tokens":49,"total_tokens":79});
    let output = parse(&response.to_string(), expected).unwrap();
    assert_eq!(output["usage"]["prompt_tokens"], 7);
    assert_eq!(output["usage"]["completion_tokens"], 72);
    assert_eq!(output["usage"]["total_tokens"], 79);
    assert_eq!(output["data"].as_array().unwrap().len(), 3);
    for (i, role) in ["background", "foreground", "foreground"]
        .iter()
        .enumerate()
    {
        assert_eq!(&output["data"][i]["role"], *role);
        assert_eq!(output["data"][i]["order"], i);
        assert_eq!(output["data"][i]["offset_x"], 0);
    }
    let (wire, expected) = encode(&edit("extract", png(16, 1, 255)));
    assert_eq!(wire["response_format"]["background"], "transparent");
    let mut padding_only = image::RgbaImage::from_pixel(1024, 1024, image::Rgba([9, 8, 7, 255]));
    padding_only.get_pixel_mut(0, 0)[3] = 0;
    let bad = result(vec![registered(padding_only)]);
    assert!(parse(&bad.to_string(), expected.clone()).is_err());
    let object = parse(&result(vec![image(4, 0)]).to_string(), expected).unwrap();
    assert_eq!(object["data"][0]["role"], "object");
}

#[test]
fn gemini_image_edits_accept_media_analysis_without_treating_it_as_an_output() {
    let background = image(2, 255);
    let subject = image(3, 0);
    let other = image(4, 0);
    for (op, blocks, outputs) in [
        ("extract", vec![&subject], vec![("object", 3, 0)]),
        (
            "layers",
            vec![&background, &subject, &other],
            vec![
                ("background", 2, 255),
                ("foreground", 3, 0),
                ("foreground", 4, 0),
            ],
        ),
    ] {
        let (wire, expected) = encode(&edit(op, png(16, 1, 255)));
        // The deployed API revision rejects explicit delivery even for inline PNG.
        assert!(wire["response_format"].get("delivery").is_none());
        let mut reply = result(vec![]);
        reply["steps"] = json!([
            {"type":"thought","summary":[other],"signature":"opaque"},
            {"type":"processing_call","id":"media-1"},
            {"type":"processing_result","call_id":"media-1","content":[background]},
            {"type":"model_output","content":blocks},
        ]);
        let actual = parse(&reply.to_string(), expected.clone()).unwrap();
        let images = actual["data"].as_array().unwrap();
        assert_eq!(images.len(), outputs.len(), "{op}");
        for (index, (role, color, alpha)) in outputs.into_iter().enumerate() {
            assert_eq!(images[index]["role"], role, "{op}");
            assert_eq!(images[index]["order"], index);
            let bytes = STANDARD
                .decode(images[index]["b64_json"].as_str().unwrap())
                .unwrap();
            let pixels = image::load_from_memory(&bytes).unwrap().into_rgba8();
            assert_eq!(pixels.dimensions(), (16, 16));
            // Transparent RGB is normalized to zero before the registered crop.
            let opaque = [color, 4, 5, 255];
            assert_eq!(
                pixels.get_pixel(0, 0).0,
                if alpha == 0 { [0; 4] } else { opaque }
            );
            assert!(pixels.pixels().skip(1).all(|p| p.0 == opaque));
        }
        reply["steps"].as_array_mut().unwrap().pop();
        assert!(parse(&reply.to_string(), expected).is_err(), "{op}");
    }
}

#[test]
fn gemini_image_edits_escaped_inline_png_is_identical_to_plain_json() {
    let (_, expected) = encode(&edit("extract", png(16, 1, 255)));
    let plain = result(vec![image(4, 0)]).to_string();
    let escaped = plain.replace("iVBOR", r"\u0069VBOR").replace('/', r"\/");
    assert_ne!(plain, escaped);
    let canonical = parse(&plain, expected.clone()).unwrap();
    assert_eq!(parse(&escaped, expected).unwrap(), canonical);
}

#[test]
fn gemini_image_edits_rejections_identify_operation_and_never_echo_provider_fields() {
    let (_, expected) = encode(&edit("extract", png(16, 1, 255)));
    let mut reply = result(vec![image(4, 0)]);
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
            format!("Gemini returned an invalid image interaction: Extract: {reason}.")
        );
        assert_eq!(error.http_status, Some(502));
        assert!(!error.retryable);
        assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
    }
}

#[test]
fn gemini_image_edits_reject_candidates_and_incomplete_or_unregistered_groups() {
    for op in ["layers", "extract_and_fill"] {
        reject_broken_stack(op);
    }
}

fn reject_broken_stack(op: &str) {
    let (_, expected) = encode(&edit(op, png(16, 1, 255)));
    let body = result(vec![image(2, 255), image(3, 0), image(4, 0)]);
    for (pointer, value) in [
        ("/model", json!("nano-banana-pro")),
        ("/model", Value::Null),
        ("/status", json!("running")),
        ("/steps/1/content", json!([image(2, 255), image(3, 0)])),
        (
            "/steps/1/content",
            json!([
                image(2, 255),
                image(3, 0),
                image(4, 0),
                image(5, 0),
                image(6, 0),
                image(7, 0),
                image(8, 0)
            ]),
        ),
        ("/steps/1/content/0", image(1, 255)),
        ("/steps/1/content/0", image(6, 0)),
        ("/steps/1/content/1", image(7, 255)),
        ("/steps/1/content/2", image(3, 0)),
        ("/steps/1/content/2/data", json!(png(3, 8, 0))),
        ("/steps/1/content/2/data", json!("https://example.invalid/")),
    ] {
        let mut bad = body.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        let error = parse(&bad.to_string(), expected.clone()).unwrap_err();
        assert_eq!(error.http_status, Some(502), "{pointer}");
        assert!(!error.retryable);
    }
    let mut candidates = body;
    candidates["candidates"] = json!([{}, {}, {}]);
    assert!(parse(&candidates.to_string(), expected).is_err());
}

fn foreground(pixels: [[u8; 4]; 4]) -> Value {
    let mut frame = image::RgbaImage::new(1024, 1024);
    for (i, pixel) in pixels.into_iter().enumerate() {
        frame.put_pixel(504 + i as u32, 504, image::Rgba(pixel));
    }
    registered(frame)
}

#[test]
fn gemini_image_edits_extract_and_fill_composites_only_foregrounds_in_native_z_order() {
    let (wire, expected) = encode(&edit("extract_and_fill", png(16, 1, 255)));
    let text = wire["input"][1]["text"].as_str().unwrap();
    assert!(text.contains("exactly 3") && text.contains("ONLY the objects"));
    assert!(text.contains("LEFT half") && text.contains("RIGHT half"));
    assert!(text.contains("own bounding box") && text.contains("not the canvas midpoint"));
    assert!(text.contains("keep every other element") && text.ends_with("移动图案"));
    let clear = [100, 77, 5, 0];
    let lower = foreground([[255, 0, 0, 128], [20, 30, 40, 255], clear, clear]);
    let upper = foreground([[0, 0, 255, 128], clear, [0, 100, 10, 75], clear]);
    let source = result(vec![image(2, 255), lower, upper]);
    let pair = parse(&source.to_string(), expected).unwrap();
    assert_eq!(pair["image_operation"], "extract_and_fill");
    assert_eq!(pair["data"].as_array().unwrap().len(), 2);
    assert_eq!(pair["data"][0]["role"], "background");
    assert_eq!(pair["data"][0]["b64_json"], png(16, 2, 255));
    assert_eq!(pair["data"][1]["role"], "object");
    assert_eq!(pair["data"][1]["order"], 1);
    let bytes = STANDARD
        .decode(pair["data"][1]["b64_json"].as_str().unwrap())
        .unwrap();
    let object = image::load_from_memory(&bytes).unwrap().into_rgba8();
    assert_eq!(object.dimensions(), (16, 16));
    assert_eq!(
        &object.as_raw()[..16],
        [85, 0, 170, 192, 20, 30, 40, 255, 0, 100, 10, 75, 0, 0, 0, 0]
    );
    assert!(object.as_raw()[16..].iter().all(|v| *v == 0));
}

#[test]
fn gemini_image_edits_single_object_rejoins_registered_halves_and_rejects_missing_half() {
    let (_, expected) = encode(&edit("extract_and_fill", png(16, 1, 255)));
    let red = [255, 0, 0, 255];
    let left = foreground([[0; 4], red, [0; 4], [0; 4]]);
    let right = foreground([[0; 4], [0; 4], red, [0; 4]]);
    let mut reply = result(vec![image(2, 255), left]);
    reply["steps"][1]["content"][0]["private"] = json!("never log this");
    let error = parse(&reply.to_string(), expected.clone()).unwrap_err();
    assert_eq!(
        error.message,
        "Gemini returned an invalid image interaction: ExtractAndFill: insufficient images."
    );
    assert!(!error.retryable);
    reply["steps"][1]["content"]
        .as_array_mut()
        .unwrap()
        .push(right);
    let pair = parse(&reply.to_string(), expected).unwrap();
    let bytes = STANDARD
        .decode(pair["data"][1]["b64_json"].as_str().unwrap())
        .unwrap();
    let rgba = image::load_from_memory(&bytes).unwrap().into_rgba8();
    assert_eq!(rgba.dimensions(), (16, 16));
    assert_eq!(rgba.get_pixel(1, 0).0, red);
    assert_eq!(rgba.get_pixel(2, 0).0, red);
    assert_eq!(rgba.pixels().filter(|p| p[3] != 0).count(), 2);
}

#[test]
fn gemini_image_edits_extract_and_fill_rejects_an_opaque_union() {
    let (_, expected) = encode(&edit("extract_and_fill", png(16, 1, 255)));
    let foreground = foreground([[11, 4, 50, 255], [0; 4], [0; 4], [0; 4]]);
    let response = result(vec![image(2, 255), image(42, 0), foreground]);
    assert!(parse(&response.to_string(), expected).is_err());
}
