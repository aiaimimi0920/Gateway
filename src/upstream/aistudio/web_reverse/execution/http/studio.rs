//! One selected account and one generation POST. Never use browser or official-API fallbacks.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use std::time::Duration;

use super::audio::{audio_format, format_audio};
use super::auth::{cookie_header, request_headers, validate_bundle, ORIGIN, RPC, USER_AGENT};
use super::bootstrap::{prepare_proof, PageContext};
use super::parts::RESPONSE_LIMIT;
use super::transport::{Exchange, Stage, Transport, DEFAULT_CAP};
use super::wire::{build_wire, parse_wire};
use super::{native, response, Fail};

const PAGE_LIMIT: usize = 8 * 1024 * 1024;

pub(super) struct StudioRequest<'a> {
    pub(super) cookies: &'a Value,
    pub(super) body: &'a Value,
    pub(super) model: &'a str,
    pub(super) timeout: Duration,
    pub(super) output_format: Option<&'a str>,
}

/// The page embeds the public RPC key as `"WIu0Nc":"<key>"`.
fn page_key(page: &str) -> Option<&str> {
    let marker = "\"WIu0Nc\":\"";
    page.match_indices(marker).find_map(|(start, _)| {
        let rest = &page[start + marker.len()..];
        let (key, _) = rest.split_once('"')?;
        (!key.is_empty() && !key.contains('\\')).then_some(key)
    })
}

pub(super) async fn run(request: StudioRequest<'_>) -> Result<Value, Fail> {
    run_with(
        request,
        native::runtime_linked,
        Transport::new,
        native::proof,
    )
    .await
}

async fn run_with<T: Exchange>(
    request: StudioRequest<'_>,
    runtime_linked: impl FnOnce() -> bool,
    connect: impl FnOnce(Duration) -> Result<T, Fail>,
    make_proof: impl AsyncFnOnce(&Value) -> Result<String, Fail>,
) -> Result<Value, Fail> {
    // All local admission happens before the first network request.
    super::admit_envelope(&request)?;
    let bundle = validate_bundle(request.cookies)?;
    let mut wire = build_wire(request.body, request.model)?;
    let audio = audio_format(request.output_format)?;
    if !runtime_linked() {
        return Err(Fail("aistudio_http_waa_helper_missing"));
    }
    let send = connect(request.timeout)?;
    let page_url = format!("{ORIGIN}/prompts/new_chat");
    let page_headers = [
        ("User-Agent", USER_AGENT.to_owned()),
        ("Cookie", cookie_header(&bundle, &page_url)),
        ("Accept", "text/html".to_owned()),
    ];
    let page = send
        .send(Stage::Bootstrap, &page_url, &page_headers, None, PAGE_LIMIT)
        .await?;
    let key = page_key(&page.text)
        .ok_or(Fail("aistudio_http_bootstrap_key_missing"))?
        .to_owned();
    let visit = format!("v1_{}", STANDARD.encode(uuid::Uuid::new_v4().to_string()));
    let headers = request_headers(&bundle, &key, &visit, RPC)?;
    let catalog = send
        .send(
            Stage::Rpc,
            &format!("{RPC}ListModels"),
            &headers,
            Some("[]".into()),
            DEFAULT_CAP,
        )
        .await?;
    let catalog = parse_wire(&catalog.text)?;
    let listed = catalog
        .get(0)
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter()
                .any(|row| row.get(0).is_some_and(|id| *id == wire.wire[0]))
        });
    if !listed {
        return Err(Fail("aistudio_http_model_unavailable"));
    }
    send.send(
        Stage::Rpc,
        &format!("{RPC}GetUserPreferences"),
        &headers,
        Some("[]".into()),
        DEFAULT_CAP,
    )
    .await?;
    // Inline bytes work without Drive OAuth consent. Never upload persistent user files as a fallback.
    let context = PageContext {
        bundle: &bundle,
        page: &page,
        key: &key,
        visit: &visit,
    };
    let prepared = prepare_proof(&send, context, &wire.binding, request.model).await?;
    // The proof process has its own 65 s limit, but never outlives this call's deadline.
    let proof = tokio::time::timeout(send.remaining()?, make_proof(&prepared.input))
        .await
        .map_err(|_| Fail("aistudio_http_deadline_exceeded"))??;
    wire.wire[4] = Value::String(proof);
    let body =
        serde_json::to_string(&wire.wire).map_err(|_| Fail("aistudio_http_request_invalid"))?;
    let result = send
        .send(
            Stage::Rpc,
            &format!("{RPC}GenerateContent"),
            &prepared.headers,
            Some(body),
            RESPONSE_LIMIT,
        )
        .await?;
    let decoded = response::decode_frames(&parse_wire(&result.text)?)?;
    format_audio(decoded, audio).await
}

#[cfg(test)]
#[path = "chain_tests.rs"]
mod chain_tests;
