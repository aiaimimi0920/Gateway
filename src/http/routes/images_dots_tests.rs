//! Multipart extraction/parser + Dots admission contracts, not full router/pipeline tests.
use super::parse_image_edit_multipart_body;
use axum::{
    body::Body,
    extract::{FromRequest, Multipart, Request},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;

use crate::{
    error::GatewayError,
    protocol::{dots::images, gemini_business::normalize_image_edits, images_ingress},
};

struct Part {
    name: &'static str,
    bytes: Vec<u8>,
    mime: Option<&'static str>,
}

fn text(name: &'static str, value: &str) -> Part {
    Part {
        name,
        bytes: value.as_bytes().to_vec(),
        mime: None,
    }
}

fn png(red: u8) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(1, 1, image::Rgb([red, 0, 0]));
    let mut output = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut output, image::ImageFormat::Png)
        .unwrap();
    output.into_inner()
}

async fn parse(extra: Vec<Part>, uploads: Vec<Vec<u8>>) -> Result<(Value, bool), GatewayError> {
    let mut parts = vec![text("model", "image-fixture"), text("prompt", "edit")];
    parts.extend(extra);
    parts.extend(uploads.into_iter().map(|bytes| Part {
        name: "image",
        bytes,
        mime: Some("image/png"),
    }));
    let mut wire = Vec::new();
    for part in parts {
        wire.extend_from_slice(
            format!(
                "--dots-boundary\r\nContent-Disposition: form-data; name=\"{}\"",
                part.name
            )
            .as_bytes(),
        );
        if let Some(mime) = part.mime {
            wire.extend_from_slice(
                format!("; filename=\"fixture.png\"\r\nContent-Type: {mime}").as_bytes(),
            );
        }
        wire.extend_from_slice(b"\r\n\r\n");
        wire.extend_from_slice(&part.bytes);
        wire.extend_from_slice(b"\r\n");
    }
    wire.extend_from_slice(b"--dots-boundary--\r\n");
    let request = Request::builder()
        .method("POST")
        .uri("/v1/images/edits")
        .header(
            "content-type",
            "multipart/form-data; boundary=dots-boundary",
        )
        .body(Body::from(wire))
        .unwrap();
    let form = Multipart::from_request(request, &()).await.unwrap();
    parse_image_edit_multipart_body(form).await
}

async fn assert_lossy_rejected(extra: Vec<Part>) -> Value {
    let (body, lossy) = parse(extra, vec![png(1)]).await.unwrap();
    assert!(lossy);
    let request = normalize_image_edits(body.clone()).unwrap();
    // The projected legacy body alone is accepted: the ingress bit protects lost semantics.
    assert!(images::prepare(&request, "image-fixture").is_ok());
    let error = images_ingress::within(lossy, async {
        tokio::task::yield_now().await;
        images::prepare(&request, "image-fixture").err().unwrap()
    })
    .await;
    assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
    assert_eq!(error.http_status, Some(400));
    assert!(!images_ingress::lossy_multipart());
    body
}

#[tokio::test]
async fn dots_multipart_preserves_options_and_upload_order() {
    let uploads = vec![png(17), png(93)];
    let (body, lossy) = parse(
        vec![
            text("n", "2"),
            text("background", "transparent"),
            text("output_format", "png"),
            text("response_format", "b64_json"),
        ],
        uploads.clone(),
    )
    .await
    .unwrap();
    assert!(!lossy);
    assert_eq!(body["background"], "transparent");
    assert_eq!(body["output_format"], "png");
    let request = normalize_image_edits(body).unwrap();
    let prepared = images_ingress::within(lossy, async {
        tokio::task::yield_now().await;
        images::prepare(&request, "image-fixture").unwrap()
    })
    .await;
    assert_eq!(prepared.path, "/backend-api/codex/images/edits");
    assert_eq!(prepared.count, 2);
    assert_eq!(prepared.body["background"], "transparent");
    assert_eq!(prepared.body["output_format"], "png");
    assert!(prepared.body.get("response_format").is_none());
    for (index, bytes) in uploads.iter().enumerate() {
        assert_eq!(prepared.images[index].0, "image/png");
        assert_eq!(&prepared.images[index].1, bytes);
        assert_eq!(
            prepared.body["images"][index]["image_url"],
            format!("data:image/png;base64,{}", STANDARD.encode(bytes))
        );
    }
    assert!(!images_ingress::lossy_multipart());
}

#[tokio::test]
async fn dots_multipart_rejects_unknown_and_product_type_fields() {
    for (name, value) in [("unknown", "ignored"), ("type", "layering")] {
        let body = assert_lossy_rejected(vec![text(name, value)]).await;
        assert!(body.get(name).is_none());
    }
}

#[tokio::test]
async fn dots_multipart_rejects_duplicate_scalars_even_when_values_match() {
    for (name, value) in [
        ("model", "image-fixture"),
        ("prompt", "edit"),
        ("n", "1"),
        ("size", "1x1"),
        ("quality", "high"),
        ("response_format", "b64_json"),
        ("background", "transparent"),
        ("output_format", "png"),
    ] {
        assert_lossy_rejected(vec![text(name, value), text(name, value)]).await;
    }
}

#[tokio::test]
async fn dots_multipart_rejects_zero_before_legacy_coercion_can_hide_it() {
    let body = assert_lossy_rejected(vec![text("n", "0")]).await;
    assert_eq!(body["n"], 1);
    for invalid in ["-1", "1.5", "true", "[]"] {
        let error = parse(vec![text("n", invalid)], vec![png(1)])
            .await
            .unwrap_err();
        assert_eq!(error.http_status, Some(400));
        assert!(error.message.contains("positive integer"));
    }
}

#[tokio::test]
async fn dots_multipart_ingress_scope_survives_await_and_restores_outer_state() {
    let (body, lossy) = parse(vec![text("type", "layering")], vec![png(1)])
        .await
        .unwrap();
    let (clean_body, clean) = parse(vec![], vec![png(2)]).await.unwrap();
    let request = normalize_image_edits(body).unwrap();
    let clean_request = normalize_image_edits(clean_body).unwrap();
    assert!(lossy);
    assert!(!clean);
    assert!(!images_ingress::lossy_multipart());
    images_ingress::within(lossy, async {
        tokio::task::yield_now().await;
        assert!(images_ingress::lossy_multipart());
        assert!(images::prepare(&request, "image-fixture").is_err());
        images_ingress::within(clean, async {
            tokio::task::yield_now().await;
            assert!(!images_ingress::lossy_multipart());
            assert!(images::prepare(&clean_request, "image-fixture").is_ok());
        })
        .await;
        assert!(images_ingress::lossy_multipart());
        assert!(images::prepare(&request, "image-fixture").is_err());
    })
    .await;
    assert!(!images_ingress::lossy_multipart());
    assert!(images::prepare(&clean_request, "image-fixture").is_ok());
}
