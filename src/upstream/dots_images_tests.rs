use super::*;
use axum::{
    extract::{Request, State},
    routing::post,
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use std::sync::{Arc, Mutex};

#[tokio::test]
async fn dots_images_fixed_product_transport_keeps_credentials_and_parameters_scoped() {
    let mut image = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(1, 1)
        .write_to(&mut image, image::ImageFormat::Png)
        .unwrap();
    let encoded = STANDARD.encode(image.into_inner());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let capture = seen.clone();
    let app = Router::new().route("/backend-api/codex/images/generations",post(
        move |State(seen):State<Arc<Mutex<Vec<(axum::http::HeaderMap, Value)>>>>, req:Request| {
            let encoded=encoded.clone();
            async move {
                let headers=req.headers().clone();
                let bytes=axum::body::to_bytes(req.into_body(),1024*1024).await.unwrap();
                seen.lock().unwrap().push((headers,serde_json::from_slice(&bytes).unwrap()));
                axum::Json(json!({"model":"image-fixture","created":42,"data":[{"b64_json":encoded}]}))
            }
        })).with_state(capture);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut headers = rquest::header::HeaderMap::new();
    headers.insert("cookie", "ambient=secret".parse().unwrap());
    let http = rquest::Client::builder()
        .no_proxy()
        .default_headers(headers)
        .build()
        .unwrap();
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter":dots::ADAPTER,"base_url":dots::BASE_URL,"auth_mode":dots::AUTH_MODE,
        "api_key":"synthetic-token","headers":{"ChatGPT-Account-ID":"fixture-account"}
    }))
    .unwrap();
    let request = crate::protocol::gemini_business::normalize_image_generations(json!({
        "model":"image-fixture","prompt":"draw","quality":"high"
    }))
    .unwrap();
    let answer = execute_at(
        &http,
        Duration::from_secs(3),
        &payload,
        &request,
        "image-fixture",
        &origin,
    )
    .await
    .unwrap();
    assert!(answer.get("usage").is_none());
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].0["authorization"], "Bearer synthetic-token");
    assert!(seen[0].0.get("cookie").is_none());
    assert_eq!(
        seen[0].1,
        json!({"model":"image-fixture","prompt":"draw","quality":"high"})
    );
    task.abort();
}

#[tokio::test]
async fn dots_images_unknown_usage_and_invalid_success_are_not_invented() {
    assert!(usage(&json!({"usage":{"input_tokens":2}})).is_none());
    assert!(response::parse(json!({"data":[]}), "fixture", 1, None)
        .await
        .is_err());
    assert!(response::parse(
        json!({"model":"other","data":[{"b64_json":"AAAA"}]}),
        "fixture",
        1,
        None,
    )
    .await
    .is_err());
    assert!(
        response::parse(json!({"error":{"message":"no"}}), "fixture", 1, None)
            .await
            .is_err()
    );
    assert_eq!(
        usage(&json!({"usage":{"input_tokens":2,"output_tokens":3,"total_tokens":5}}))
            .unwrap()
            .total_tokens,
        5
    );
}

#[tokio::test]
async fn dots_images_fully_decode_and_match_requested_and_declared_format() {
    for (format, label) in [
        (image::ImageFormat::Png, "png"),
        (image::ImageFormat::Jpeg, "jpeg"),
        (image::ImageFormat::WebP, "webp"),
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(2, 2)
            .write_to(&mut bytes, format)
            .unwrap();
        let bytes = bytes.into_inner();
        let answer = json!({"data":[{"b64_json":STANDARD.encode(&bytes)}],"output_format":label,
            "usage":{"input_tokens":2,"output_tokens":3,"total_tokens":5,"private":"not returned"}});
        let parsed = response::parse(answer.clone(), "fixture", 1, Some(label))
            .await
            .unwrap();
        assert!(parsed["usage"].get("private").is_none());
        assert!(response::parse(answer.clone(), "fixture", 1, Some("gif"))
            .await
            .is_err());
        let mut truncated = answer.clone();
        truncated["data"][0]["b64_json"] = json!(STANDARD.encode(&bytes[..bytes.len().min(12)]));
        assert!(response::parse(truncated, "fixture", 1, None)
            .await
            .is_err());
        for (key, value) in [
            ("output_format", json!(5)),
            ("size", json!({})),
            ("size", json!("1x1")),
            ("background", json!("bad")),
            (
                "usage",
                json!({"input_tokens":2,"output_tokens":3,"total_tokens":1}),
            ),
            (
                "usage",
                json!({"input_tokens":2,"output_tokens":3,"total_tokens":5,
                "input_tokens_details":{"cached_tokens":3}}),
            ),
        ] {
            let mut invalid = answer.clone();
            invalid[key] = value;
            assert!(
                response::parse(invalid, "fixture", 1, None).await.is_err(),
                "{key}"
            );
        }
    }
}
