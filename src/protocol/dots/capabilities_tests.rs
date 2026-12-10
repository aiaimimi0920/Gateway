use super::{images, request::prepare};
use crate::protocol::{gemini_business, openai, responses};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

fn image(format: image::ImageFormat) -> String {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(2, 2)
        .write_to(&mut bytes, format)
        .unwrap();
    let mime = if format == image::ImageFormat::Png {
        "image/png"
    } else {
        "image/jpeg"
    };
    format!("data:{mime};base64,{}", STANDARD.encode(bytes.into_inner()))
}

fn schema() -> Value {
    json!({"type":"object","properties":{"answer":{"type":"string"}},"required":["answer"],"additionalProperties":false})
}

#[test]
fn dots_structured_schema_is_native_unchanged_in_both_protocols() {
    let format = json!({"type":"json_schema","name":"result","strict":true,"schema":schema()});
    let response = responses::normalize_responses(json!({
        "model":"fixture","input":"hi","text":{"format":format},
        "reasoning":{"effort":"high","summary":"auto"}
    }))
    .unwrap();
    let prepared = prepare(&response, "fixture").unwrap();
    assert_eq!(prepared.add_message["outputSchema"], schema());
    assert_eq!(
        prepared.add_message["summary"]["string"],
        "REASONING_SUMMARY_STRING_AUTO"
    );
    assert!(prepared.summary);
    let chat = openai::normalize_chat_completions(json!({
        "model":"fixture","messages":[{"role":"user","content":"hi"}],
        "response_format":{"type":"json_schema","json_schema":{
            "name":"result","strict":true,"schema":schema()
        }}
    }))
    .unwrap();
    assert_eq!(
        prepare(&chat, "fixture").unwrap().add_message["outputSchema"],
        schema()
    );
}

#[test]
fn dots_schema_and_summary_do_not_downgrade_unsupported_semantics() {
    for format in [
        json!({"type":"json_object"}),
        json!({"type":"json_schema","name":"r","strict":false,"schema":schema()}),
        json!({"type":"json_schema","name":"r","strict":true,"schema":{"type":"object","properties":{}}}),
        json!({"type":"json_schema","name":"r","strict":true,"schema":{"type":"object","properties":{},"required":[],"additionalProperties":false,"$ref":"https://example.invalid"}}),
    ] {
        let req = responses::normalize_responses(
            json!({"model":"fixture","input":"hi","text":{"format":format}}),
        )
        .unwrap();
        assert!(prepare(&req, "fixture").is_err());
    }
    for summary in ["concise", "detailed", "raw"] {
        let req = responses::normalize_responses(
            json!({"model":"fixture","input":"hi","reasoning":{"summary":summary}}),
        )
        .unwrap();
        assert!(prepare(&req, "fixture").is_err());
    }
    let chat = openai::normalize_chat_completions(json!({
        "model":"fixture","messages":[{"role":"user","content":"hi"}],
        "response_format":{"type":"json_schema","json_schema":{
            "type":"ignored","name":"r","strict":true,"schema":schema()
        }}
    }))
    .unwrap();
    assert!(prepare(&chat, "fixture").is_err());
    let mut invalid_schema = schema();
    invalid_schema["properties"]["answer"]["type"] = json!(["string", "string"]);
    let req = responses::normalize_responses(json!({
        "input":"hi","text":{"format":{"type":"json_schema","name":"r","strict":true,"schema":invalid_schema}}
    })).unwrap();
    assert!(prepare(&req, "fixture").is_err());
}

#[test]
fn dots_images_are_native_parts_in_user_input_and_tool_results() {
    for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
        let url = image(format);
        let req = responses::normalize_responses(json!({
            "model":"fixture","input":[{"role":"user","content":[
                {"type":"input_text","text":"describe"},{"type":"input_image","image_url":url}
            ]}]
        }))
        .unwrap();
        let prepared = prepare(&req, "fixture").unwrap();
        assert_eq!(
            prepared.add_message["input"]["values"][1]["image"]["image"]["url"],
            url
        );
        assert_eq!(prepared.images.len(), 1);
        let req = responses::normalize_responses(json!({"model":"fixture","input":[{
            "type":"function_call_output","call_id":"call_dots_test","output":[
                {"type":"input_text","text":"screenshot"},{"type":"input_image","image_url":url}
            ]
        }]}))
        .unwrap();
        let prepared = prepare(&req, "fixture").unwrap();
        assert_eq!(
            prepared.tool_results[0].content_items[1]["inputImage"]["imageUrl"],
            url
        );
    }
}

#[test]
fn dots_inline_images_reject_urls_detail_bad_encoding_and_aggregate_limits() {
    for (url, detail) in [
        ("https://example.invalid/image".into(), "auto"),
        (image(image::ImageFormat::Png), "high"),
        ("data:image/png;base64,!!!!".into(), "auto"),
        (
            format!(
                "data:image/png;base64,{}",
                STANDARD.encode([0xff, 0xd8, 0xff])
            ),
            "auto",
        ),
    ] {
        let req = openai::normalize_chat_completions(json!({"model":"fixture","messages":[{
            "role":"user","content":[{"type":"image_url","image_url":{"url":url,"detail":detail}}]
        }]}))
        .unwrap();
        assert!(prepare(&req, "fixture").is_err());
    }
    let url = image(image::ImageFormat::Png);
    let req = responses::normalize_responses(json!({"model":"fixture","input":[{
        "role":"user","content":(0..5).map(|_| json!({"type":"input_image","image_url":url})).collect::<Vec<_>>()
    }]})).unwrap();
    assert!(prepare(&req, "fixture").is_err());
}

#[test]
fn dots_images_generation_edit_contract_and_rejections() {
    let req = gemini_business::normalize_image_generations(json!({
        "model":"image-fixture","prompt":"paint","n":2,"size":"1024x1024",
        "quality":"high","background":"transparent","output_format":"png","response_format":"b64_json"
    })).unwrap();
    let p = images::prepare(&req, "image-fixture").unwrap();
    assert_eq!(p.path, "/backend-api/codex/images/generations");
    assert_eq!(p.body["n"], 2);
    assert!(p.body.get("response_format").is_none());
    for (key, value) in [
        ("mask", json!({})),
        ("style", json!("vivid")),
        ("stream", json!(true)),
        ("n", json!(0)),
        ("response_format", json!("url")),
        ("gif", json!({})),
        ("input_fidelity", json!("high")),
        ("size", json!("garbage")),
        ("size", json!("0x1024")),
        ("size", json!("512X512")),
    ] {
        let mut bad = req.clone();
        bad.raw_body[key] = value;
        assert!(images::prepare(&bad, "image-fixture").is_err(), "{key}");
    }
    let url = image(image::ImageFormat::Png);
    let edit =
        gemini_business::normalize_image_edits(json!({"model":"image-fixture","prompt":"edit",
        "images":[{"mime_type":"image/png","base64":url.split_once(',').unwrap().1}]}))
        .unwrap();
    let p = images::prepare(&edit, "image-fixture").unwrap();
    assert_eq!(p.path, "/backend-api/codex/images/edits");
    assert_eq!(p.body["images"][0]["image_url"], url);
}

#[tokio::test]
async fn dots_lossy_multipart_is_rejected_without_affecting_json() {
    let req =
        gemini_business::normalize_image_generations(json!({"model":"fixture","prompt":"draw"}))
            .unwrap();
    crate::protocol::images_ingress::within(true, async {
        assert!(images::prepare(&req, "fixture").is_err());
    })
    .await;
    assert!(images::prepare(&req, "fixture").is_ok());
}

#[cfg(feature = "line-dots-cloud-session-api")]
#[tokio::test]
async fn dots_image_full_decode_rejects_truncated_jpeg_before_send() {
    let good = super::media::data_url(&image(image::ImageFormat::Jpeg)).unwrap();
    assert!(
        crate::upstream::dots_input_images::validate_images(vec![good])
            .await
            .is_ok()
    );
    assert!(crate::upstream::dots_input_images::validate_images(vec![(
        "image/jpeg".into(),
        vec![0xff, 0xd8, 0xff, 0]
    )])
    .await
    .is_err());
}
