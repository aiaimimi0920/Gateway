use crate::descriptor::{
    find_by_preset, EndpointSurface, ProviderAuthKind, ProviderDescriptor, ProviderUiFieldSpec,
};
use crate::opencode::{
    valid_opencode_api_key, OPENCODE_CONSOLE_DESCRIPTOR, OPENCODE_DESCRIPTORS,
    OPENCODE_GO_DESCRIPTOR,
};
use crate::sse::{BoundedSseDecoder, SseEventFrame};

const SAMPLE_FIELDS: &[ProviderUiFieldSpec] = &[ProviderUiFieldSpec {
    key: "api_key",
    label_zh: "API Key",
    label_en: "API Key",
    secret: true,
    required: true,
    placeholder: "sk-...",
}];

const SAMPLE_PROVIDER: ProviderDescriptor = ProviderDescriptor {
    line_feature: "line-sample-official-api",
    preset_id: "sample-api",
    vendor_key: "sample",
    vendor_name: "Sample AI",
    default_base_url: "https://api.sample.ai/v1",
    allowed_base_urls: &["https://api.sample.ai/v1"],
    models_catalog_path: Some("/models"),
    auth_kind: ProviderAuthKind::BearerApiKey,
    endpoints: &[EndpointSurface::ChatCompletions, EndpointSurface::Responses],
    ui_fields: SAMPLE_FIELDS,
};

#[test]
fn validates_exact_https_origin_and_rejects_spoofed_or_unsafe_urls() {
    assert_eq!(
        SAMPLE_PROVIDER
            .validate_base_url("https://api.sample.ai/v1/")
            .expect("valid origin"),
        "https://api.sample.ai/v1"
    );
    assert_eq!(
        SAMPLE_PROVIDER
            .resolve_models_url("https://api.sample.ai/v1")
            .expect("models url"),
        Some("https://api.sample.ai/v1/models".to_string())
    );
    for invalid in [
        "",
        "http://api.sample.ai/v1",
        "https://user:pass@api.sample.ai/v1",
        "https://api.sample.ai/v1?api_key=leak",
        "https://api.sample.ai/v1#frag",
        "https://api.sample.ai.evil.invalid/v1",
        "https://console.sample.ai/v1",
    ] {
        assert!(
            SAMPLE_PROVIDER.validate_base_url(invalid).is_err(),
            "expected rejection for {invalid}"
        );
    }
}

#[test]
fn registry_lookup_and_endpoint_capabilities_match_declaration() {
    let registry = [SAMPLE_PROVIDER];
    let found = find_by_preset(&registry, "sample-api").expect("find sample-api");
    assert!(found.supports_endpoint(EndpointSurface::ChatCompletions));
    assert!(!found.supports_endpoint(EndpointSurface::AnthropicMessages));
    assert!(find_by_preset(&registry, "unknown").is_none());
}

#[test]
fn sse_decoder_handles_split_chunks_crlf_comments_and_overflow_bounds() {
    let mut decoder = BoundedSseDecoder::new(1024);
    assert!(decoder
        .push_chunk(b": keepalive\r\nevent: message_start\r\nda")
        .unwrap()
        .is_empty());
    let frames = decoder
        .push_chunk(b"ta: {\"ok\":true}\r\n\r\ndata: [DONE]\n\n")
        .expect("decode frames");
    assert_eq!(
        frames,
        vec![
            SseEventFrame {
                event: Some("message_start".to_string()),
                data: "{\"ok\":true}".to_string(),
            },
            SseEventFrame {
                event: None,
                data: "[DONE]".to_string(),
            },
        ]
    );

    let mut tiny = BoundedSseDecoder::new(1024);
    let oversized = vec![b'a'; 2048];
    assert!(tiny.push_chunk(&oversized).is_err());

    let mut coalesced = BoundedSseDecoder::new(1024);
    let mut batch = Vec::new();
    for i in 0..80 {
        let delim = match i % 3 {
            0 => "\n\n",
            1 => "\n\r\n",
            _ => "\r\n\n",
        };
        batch.extend_from_slice(format!("data: {{\"n\":{i}}}{delim}").as_bytes());
    }
    assert!(batch.len() > 1024);
    let batch_frames = coalesced
        .push_chunk(&batch)
        .expect("coalesced multi-frame chunk within per-frame bound");
    assert_eq!(batch_frames.len(), 80);
    assert_eq!(batch_frames[0].data, "{\"n\":0}");
    assert_eq!(batch_frames[79].data, "{\"n\":79}");
}

#[test]
fn sse_ignores_only_stream_leading_bom_even_when_fragmented_or_at_eof() {
    let mut decoder = BoundedSseDecoder::new(1024);
    for byte in b"\xef\xbb\xbfdata: first\r\n\r" {
        assert!(decoder.push_chunk(&[*byte]).unwrap().is_empty());
    }
    assert_eq!(decoder.push_chunk(b"\n").unwrap()[0].data, "first");
    assert!(decoder
        .push_chunk(b"\xef\xbb\xbfdata: ignored\n\n")
        .unwrap()
        .is_empty());
    assert!(decoder
        .push_chunk(b"data:\xef\xbb\xbfkept")
        .unwrap()
        .is_empty());
    assert_eq!(decoder.finish().unwrap().unwrap().data, "\u{feff}kept");
    let mut eof = BoundedSseDecoder::new(1024);
    eof.push_chunk(b"\xef\xbb\xbfdata: ok").unwrap();
    assert_eq!(eof.finish().unwrap().unwrap().data, "ok");
    let mut limited = BoundedSseDecoder::new(1024);
    let wire = format!("\u{feff}data:{}\n\n", "a".repeat(1015));
    assert_eq!(wire.len(), 1025);
    assert!(limited.push_chunk(wire.as_bytes()).is_err());
    assert!(limited
        .push_chunk(b"\xef\xbb\xbfdata: late\n\n")
        .unwrap()
        .is_empty());
}

#[test]
fn sse_fragmentation_preserves_exact_wire_limit_and_all_supported_delimiters() {
    for delimiter in ["\n\n", "\n\r\n", "\r\n\n", "\r\n\r\n"] {
        let payload = "x".repeat(1024 - "data:".len() - delimiter.len());
        let wire = format!("data:{payload}{delimiter}data:tail{delimiter}");
        for size in [1, 2, 3, 7, 511, 1024, 2048] {
            let mut decoder = BoundedSseDecoder::new(1024);
            let frames: Vec<_> = wire
                .as_bytes()
                .chunks(size)
                .flat_map(|chunk| decoder.push_chunk(chunk).unwrap())
                .collect();
            assert_eq!(frames.len(), 2);
            assert_eq!(frames[0].data, payload);
            assert_eq!(frames[1].data, "tail");
            assert!(decoder.finish().unwrap().is_none());
        }
    }
}

#[test]
fn sse_caps_buffer_growth_and_releases_large_storage_after_completion_or_errors() {
    let mut non_pow2 = BoundedSseDecoder::new(1500);
    let partial = vec![b'x'; 1100];
    assert!(non_pow2.push_chunk(&partial).unwrap().is_empty());
    assert!(non_pow2.buffer_capacity() <= 1500);
    assert!(non_pow2.finish().unwrap().is_none());
    assert_eq!(non_pow2.buffer_capacity(), 0);

    let mut large = BoundedSseDecoder::new(256 * 1024);
    let big_wire = format!("data: {}\n\n", "a".repeat(128 * 1024));
    let frames = large.push_chunk(big_wire.as_bytes()).unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].data.len(), 128 * 1024);
    assert_eq!(large.buffer_capacity(), 0);

    let mut bad_utf8 = BoundedSseDecoder::new(256 * 1024);
    let mut invalid = vec![b'a'; 80 * 1024];
    invalid.push(0xff);
    invalid.extend_from_slice(b"\n\n");
    assert!(bad_utf8.push_chunk(&invalid).is_err());
    assert_eq!(bad_utf8.buffer_capacity(), 0);

    let mut bom_empty = BoundedSseDecoder::new(1024);
    let mut frames = Vec::new();
    for byte in b"\xef\xbb\xbf\r\n\r\ndata: next\n\n" {
        frames.extend(bom_empty.push_chunk(&[*byte]).unwrap());
    }
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].data, "next");
    assert!(bom_empty.finish().unwrap().is_none());
    let mut bom_only_eof = BoundedSseDecoder::new(1024);
    assert!(bom_only_eof.push_chunk(b"\xef\xbb\xbf").unwrap().is_empty());
    assert!(bom_only_eof.finish().unwrap().is_none());
}

#[test]
fn opencode_descriptors_lock_console_and_go_origins_and_keys() {
    // Console and Go must stay registered; other OpenCode lanes may coexist in the list.
    assert!(OPENCODE_DESCRIPTORS.len() >= 2);
    assert_eq!(
        find_by_preset(OPENCODE_DESCRIPTORS, "opencode-api")
            .unwrap()
            .default_base_url,
        "https://opencode.ai/inference/openai/v1"
    );
    assert_eq!(
        find_by_preset(OPENCODE_DESCRIPTORS, "opencode-go-api")
            .unwrap()
            .default_base_url,
        "https://opencode.ai/inference/go/openai/v1"
    );
    assert!(OPENCODE_CONSOLE_DESCRIPTOR
        .validate_base_url(OPENCODE_GO_DESCRIPTOR.default_base_url)
        .is_err());
    assert!(OPENCODE_GO_DESCRIPTOR
        .validate_base_url(OPENCODE_CONSOLE_DESCRIPTOR.default_base_url)
        .is_err());
    assert!(valid_opencode_api_key("oc_sk_1a2b3c4d5e6f_synthetic"));
    assert!(valid_opencode_api_key("sk-legacy-zen-synthetic"));
    for bad in [
        "",
        "public",
        "PUBLIC",
        "sk-your-zen-key",
        "oc_sk_...",
        "oc_sk_",
        "sk-",
        "oc_sk_has space",
        "bearer_token_without_prefix",
    ] {
        assert!(!valid_opencode_api_key(bad), "expected rejection for {bad}");
    }
}
