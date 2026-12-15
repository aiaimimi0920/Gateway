//! A single stateless official Gemini request. Keep the existing provider,
//! quota, proxy and timeout policies; never follow redirects or replay uploads.

use crate::error::{
    classify_network_error, classify_upstream_error, retry_after_from_headers, GatewayError,
};
use crate::protocol::canonical::CanonicalRelayRequest;
use crate::protocol::gemini::api::image_edits::{accepts, invalid, parse, stop, validate};
use crate::protocol::upstream_body::collect_bounded_upstream_text_with_limit;
use crate::routing::candidate::ProviderAccountPayload;
use serde_json::Value;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime};
use tokio::sync::Semaphore;

static REQUESTS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(2)));

fn request(
    http: &rquest::Client,
    timeout: Duration,
    payload: &ProviderAccountPayload,
) -> Result<rquest::RequestBuilder, GatewayError> {
    if !accepts(payload) {
        return Err(invalid());
    }
    // Do not forward browser cookies, caller headers or credentials from other lanes.
    let headers = super::transport::build_official_headers(payload, None);
    let key = headers
        .get("x-goog-api-key")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            stop(GatewayError::unauthorized(
                "Gemini image edits require a configured API key.",
            ))
        })?;
    Ok(http
        .post(format!(
            "{}/interactions",
            payload.base_url.trim_end_matches('/')
        ))
        .default_headers(false)
        .redirect(rquest::redirect::Policy::none())
        .timeout(timeout)
        .header("x-goog-api-key", key.clone())
        .header("api-revision", "2026-05-20")
        .header("accept", "application/json")
        .header("content-type", "application/json"))
}

// A byte-backed request is replayable by the shared client's transport policy.
// Retain the configured client, but make this one-shot upload non-cloneable.
fn upload(builder: rquest::RequestBuilder, bytes: Vec<u8>) -> rquest::RequestBuilder {
    let len = bytes.len();
    let chunks =
        futures::stream::once(async move { Ok::<_, std::io::Error>(bytes::Bytes::from(bytes)) });
    builder
        .header("content-length", len.to_string())
        .body(rquest::Body::wrap_stream(chunks))
}

pub(super) async fn execute(
    http: &rquest::Client,
    timeout: Duration,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<Value, GatewayError> {
    let builder = request(http, timeout, payload)?;
    // Budget the whole transaction, including owned inputs and up to 44 MiB of
    // response text. Never reject a paid response for a second local admission.
    let permit = REQUESTS.clone().try_acquire_owned().map_err(|_| {
        stop(
            GatewayError::service_unavailable("Gemini image workers are busy.")
                .with_code("gemini_image_workers_busy"),
        )
    })?;
    let input = validate(req, model)?;
    // A cancelled async caller must not release capacity while its worker runs.
    let (encoded, permit) = tokio::task::spawn_blocking(move || (input.encode(), permit))
        .await
        .map_err(|_| worker_error())?;
    let (bytes, expected) = encoded?;
    let provider = payload.adapter.as_str();
    let upstream = upload(builder, bytes)
        .send()
        .await
        .map_err(|error| stop(classify_network_error(&error, Some(provider))))?;
    if !upstream.status().is_success() {
        // Never feed prompt- or pixel-bearing error text into the audit log.
        let delay = retry_after_from_headers(upstream.headers(), SystemTime::now());
        return Err(stop(
            classify_upstream_error(
                upstream.status().as_u16(),
                "Gemini image interaction failed.",
                Some(provider),
            )
            .with_retry_after_ms(delay),
        ));
    }
    let text = collect_bounded_upstream_text_with_limit(
        upstream,
        "Gemini image interaction",
        44 * 1024 * 1024,
    )
    .await
    .map_err(stop)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        parse(&text, expected)
    })
    .await
    .map_err(|_| worker_error())?
}

fn worker_error() -> GatewayError {
    stop(GatewayError::server_error("Gemini image worker failed."))
}

#[cfg(test)]
#[tokio::test]
async fn gemini_image_edits_json_to_configured_official_request_and_reply_without_io() {
    use crate::http::extractors::JsonBody;
    use crate::protocol::gemini::api::image_edits::MODEL;
    use crate::protocol::gemini_business::normalize_image_edits as normalize;
    use crate::routing::config::RouteConfigStore;
    use crate::routing::protocol_resolution::finalize_candidate_protocol_family;
    use axum::extract::{FromRequest, Request};
    use base64::{engine::general_purpose::STANDARD, Engine};
    use http_body_util::BodyExt;
    use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};
    use serde_json::json;

    fn png(red: u8, alpha: u8) -> String {
        let mut pixels = [red, 3, 4, 255].repeat(1024 * 1024);
        pixels[3] = alpha;
        let mut data = Vec::new();
        PngEncoder::new(&mut data)
            .write_image(&pixels, 1024, 1024, ExtendedColorType::Rgba8)
            .unwrap();
        STANDARD.encode(data)
    }

    let images = [7, 42, 19].map(|red| json!({"mime_type":"image/png","base64":png(red,255)}));
    let body = json!({"model":MODEL, "prompt":"只修改选区",
        "images":images,"mask":{"mime_type":"image/png","base64":png(1,0)},
        "response_format":"b64_json"});
    let incoming = Request::builder()
        .method("POST")
        .uri("/v1/images/edits")
        .header("content-type", "application/json")
        .header("cookie", "private")
        .body(axum::body::Body::from(body.to_string()))
        .unwrap();
    let JsonBody(input) = JsonBody::from_request(incoming, &()).await.unwrap();
    let canonical = normalize(input).unwrap();
    assert_eq!(canonical.raw_body, body);
    for (field, value) in [("source", json!("unrelated")), ("model", json!("other"))] {
        let mut conflict = body.clone();
        conflict[field] = value;
        assert!(validate(&normalize(conflict).unwrap(), MODEL).is_err());
    }
    let store = RouteConfigStore::from_document(
        serde_json::from_value(json!({
            "providers":[{"id":"official","preset":"gemini-api",
                "base_url":"https://generativelanguage.googleapis.com/v1beta",
                "api_key":"synthetic","supported_models":[MODEL]}]
        }))
        .unwrap(),
    )
    .unwrap();
    let mut candidate = store.resolve_candidates(Some(MODEL)).remove(0);
    assert_eq!(
        finalize_candidate_protocol_family(&mut candidate, &canonical),
        Some(false)
    );
    assert!(super::supports_media_endpoint(canonical.endpoint_kind));
    assert_eq!(
        candidate.protocol_family,
        crate::protocol::registry::GEMINI_CANVAS_IMAGES_FAMILY
    );
    let model = candidate.upstream_model.as_deref().unwrap();
    let (bytes, expected) = validate(&canonical, model).unwrap().encode().unwrap();
    let client = rquest::Client::builder().no_proxy().build().unwrap();
    {
        let _saturated = REQUESTS.try_acquire_many(2).unwrap();
        // An invalid model proves busy admission precedes validation and cannot perform I/O.
        let err = execute(
            &client,
            Duration::from_secs(1),
            &candidate.payload,
            &canonical,
            "invalid",
        )
        .await
        .unwrap_err();
        assert_eq!(err.code.as_deref(), Some("gemini_image_workers_busy"));
        assert!(crate::protocol::dots::local_neutral(&err));
    }
    assert_eq!(REQUESTS.available_permits(), 2);
    let builder = request(&client, Duration::from_secs(30), &candidate.payload).unwrap();
    let len = bytes.len();
    let mut outgoing = upload(builder, bytes).build().unwrap();
    assert!(outgoing.try_clone().is_none());
    assert_eq!(outgoing.headers()["content-length"], len.to_string());
    assert_eq!(outgoing.headers()["api-revision"], "2026-05-20");
    assert_eq!(outgoing.method(), rquest::Method::POST);
    assert_eq!(
        outgoing.uri().to_string(),
        "https://generativelanguage.googleapis.com/v1beta/interactions"
    );
    assert_eq!(outgoing.headers()["x-goog-api-key"], "synthetic");
    assert!(!outgoing.headers().contains_key("cookie"));
    assert!(!outgoing.headers().contains_key("authorization"));
    let bytes = outgoing
        .body_mut()
        .take()
        .unwrap()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let wire: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(wire["model"], MODEL);
    assert_eq!(wire["store"], false);
    assert_eq!(
        wire["response_format"],
        json!({"type":"image","mime_type":"image/png"})
    );
    let input = &wire["input"];
    assert_eq!(input.as_array().unwrap().len(), 5);
    assert_eq!(input[0]["annotations"][0]["reference_type"], "base_image");
    for i in 0..3 {
        assert_eq!(input[i]["data"], images[i]["base64"]);
    }
    assert_eq!(input[3]["annotations"][0]["reference_type"], "mask");
    let mask = STANDARD.decode(input[3]["data"].as_str().unwrap()).unwrap();
    let mask = image::load_from_memory(&mask).unwrap().into_luma8();
    assert_eq!(&mask.as_raw()[..2], &[255, 0]);
    assert_eq!(input[4]["text"], "只修改选区");
    let output = png(67, 255);
    let reply = json!({"object":"interaction","status":"completed","model":MODEL,
        "steps":[{"type":"model_output","content":[{"type":"image","mime_type":"image/png","data":output}]}]});
    assert_eq!(
        parse(&reply.to_string(), expected).unwrap(),
        json!({
            "model":MODEL,
            "data":[{"b64_json":output, "mime_type":"image/png", "order":0}]
        })
    );
}
