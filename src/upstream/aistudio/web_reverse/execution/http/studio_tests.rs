//! Offline contracts for the Rust Playground codec. No network, engine or account material.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

use super::audio::{format_audio, AudioFormat};
use super::auth::{cookie_header, sign_for_test, validate_bundle};
use super::bootstrap::logging_extension;
use super::generation::generation_config;
use super::native::decode_for_test;
use super::response::decode_frames;
use super::studio::StudioRequest;
use super::transport::admit_for_test;
use super::wire::{build_wire, parse_wire};
use super::{admit_envelope, failure, Fail};
use crate::upstream::gemini::api::parse_generate_content_response;

fn cookie(name: &str) -> Value {
    json!({"name": name, "value": "fixture-only", "domain": ".google.com", "path": "/", "secure": true, "expires": -1})
}

pub(super) fn bundle() -> Value {
    json!({"schemaVersion": 1, "provider": "aistudio-web", "authUser": "0",
        "cookies": [cookie("SAPISID"), cookie("__Secure-1PAPISID"), cookie("__Secure-3PAPISID")]})
}

fn code<T>(result: Result<T, Fail>) -> &'static str {
    match result {
        Err(fail) => fail.0,
        Ok(_) => panic!("expected Err"),
    }
}

#[test]
fn cookie_material_is_bounded_scoped_and_signed() {
    let auth = validate_bundle(&bundle()).unwrap();
    assert_eq!(cookie_header(&auth, "https://evil.example/"), "");
    assert_eq!(cookie_header(&auth, "http://aistudio.google.com/"), "");
    assert!(cookie_header(&auth, "https://aistudio.google.com/").contains("SAPISID=fixture-only"));
    let signed = sign_for_test(&auth, 1000).unwrap();
    assert_eq!(signed.split(' ').count(), 6);
    assert!(signed.starts_with("SAPISIDHASH 1000_"));
    let mut bad = bundle();
    bad["authUser"] = json!("not-index");
    assert_eq!(
        code(validate_bundle(&bad)),
        "aistudio_http_cookie_material_invalid"
    );
    bad = bundle();
    bad["cookies"] = json!([cookie("SAPISID")]);
    assert_eq!(
        code(validate_bundle(&bad)),
        "aistudio_http_signing_cookie_missing"
    );
    bad = bundle();
    bad["cookies"][0]["partitionKey"] = json!("https://other.example");
    assert_eq!(
        code(validate_bundle(&bad)),
        "aistudio_http_cookie_material_invalid"
    );
}

#[test]
fn wire_preserves_conversation_and_binds_every_part_in_order() {
    let body = json!({"contents": [
        {"role": "user", "parts": [{"text": "one"}]},
        {"role": "model", "parts": [{"text": "two"}]},
        {"role": "user", "parts": [{"text": "three"}, {"inlineData": {"mimeType": "image/png", "data": "iVBORw=="}}]}],
        "systemInstruction": {"parts": [{"text": "system"}]}, "generationConfig": {"maxOutputTokens": 256}});
    let request = build_wire(&body, "models/gemini-fixture").unwrap();
    assert_eq!(request.binding, "one two three iVBORw==");
    assert_eq!(request.wire[0], "models/gemini-fixture");
    assert_eq!(request.wire[5][0][0][1], "system");
    assert_eq!(request.wire[3][3], 256);
    assert_eq!(
        request.wire[1][2][0][1],
        json!([null, null, ["image/png", "iVBORw=="]])
    );
    assert!(request.wire[4].is_null());
    assert_eq!(request.wire.len(), 11);
    let missing_type = json!({"contents": [{"parts": [{"inlineData": {"data": "fixture"}}]}]});
    assert_eq!(
        code(build_wire(&missing_type, "fixture")),
        "aistudio_http_media_type_unsupported"
    );
    let remote = json!({"contents": [{"parts": [{"fileData": {"fileUri": "https://example.invalid/private"}}]}]});
    assert_eq!(
        code(build_wire(&remote, "fixture")),
        "aistudio_http_remote_media_unsupported"
    );
    let audio = json!({"contents": [{"parts": [{"type": "input_audio", "input_audio": {"format": "wav", "data": "AAAA"}}]}]});
    assert_eq!(
        build_wire(&audio, "fixture").unwrap().wire[1][0][0][0][2][0],
        "audio/wav"
    );
    let system_media = json!({"contents": [{"parts": [{"text": "x"}]}],
        "systemInstruction": {"parts": [{"inlineData": {"mimeType": "image/png", "data": "iVBORw=="}}]}});
    assert_eq!(
        code(build_wire(&system_media, "fixture")),
        "aistudio_http_system_text_only"
    );
    assert_eq!(
        code(build_wire(&json!({"contents": []}), "fixture")),
        "aistudio_http_request_invalid"
    );
    assert_eq!(
        code(build_wire(&body, "bad model")),
        "aistudio_http_request_invalid"
    );
}

#[test]
fn envelope_includes_escaped_system_text_and_all_worker_fields() {
    let cookies = bundle();
    let admit = |body: &Value| {
        admit_envelope(&StudioRequest {
            cookies: &cookies,
            body,
            model: "fixture",
            timeout: std::time::Duration::from_secs(60),
            output_format: Some("wav"),
        })
    };
    for key in ["systemInstruction", "system_instruction"] {
        let mut body = json!({"contents": [{"parts": [{"text": "x"}]}]});
        body[key] = json!({"parts": [{"text": ""}]});
        let base = json!({"cookies": cookies, "body": body, "model": "fixture",
            "timeoutMs": 60000, "outputFormat": "wav"});
        let room = 9 * 1024 * 1024 - serde_json::to_vec(&base).unwrap().len();
        body[key]["parts"][0]["text"] = Value::String("x".repeat(room));
        assert_eq!(admit(&body), Ok(()));
        let Value::String(text) = &mut body[key]["parts"][0]["text"] else {
            unreachable!()
        };
        // Same UTF-8 input length, one additional serialized byte from the escape.
        text.replace_range(..1, "\n");
        let reason = code(admit(&body));
        assert_eq!(reason, "aistudio_http_input_limit");
        let error = failure(reason);
        assert_eq!(error.http_status, Some(413));
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
    }
}

#[test]
fn visible_text_budget_counts_media_separators_across_contents() {
    let mut body = json!({"contents": [
        {"parts": [{"text": "x".repeat(8191)}]},
        {"parts": [{"inline_data": {"mime_type": "audio/wav", "data": "AAAA"}}]},
    ], "system_instruction": {"parts": [{"text": "system"}]}});
    let request = build_wire(&body, "fixture").unwrap();
    assert_eq!(request.wire[5][0][0][1], "system");
    assert!(request.binding.ends_with("x AAAA"));
    body["contents"][0]["parts"][0]["text"] = json!("x".repeat(8192));
    let reason = code(build_wire(&body, "fixture"));
    assert_eq!(reason, "aistudio_http_prompt_limit");
    assert_eq!(failure(reason).http_status, Some(400));
}

#[test]
fn media_admission_borrows_all_data_uri_forms_and_distinguishes_upstream_errors() {
    let uri = "data:application/pdf;base64,AAAA";
    for part in [
        json!({"fileData": {"fileUri": uri, "mimeType": "image/png"}}),
        json!({"file_data": {"file_uri": uri}}),
        json!({"type": "file", "file": {"file_data": uri, "filename": "name"}}),
        json!({"type": "input_file", "file_data": uri}),
    ] {
        let body = json!({"contents": [{"parts": [part]}]});
        let request = build_wire(&body, "fixture").unwrap();
        assert_eq!(request.binding, "AAAA");
        assert_eq!(
            request.wire[1][0][0][0][2],
            json!(["application/pdf", "AAAA"])
        );
    }
    let part = json!({"inlineData": {"mimeType": "audio/wav", "data": "AAAA"}});
    let body = json!({"contents": [{"parts": vec![part; 17]}]});
    let reason = code(build_wire(&body, "fixture"));
    assert_eq!(reason, "aistudio_http_media_limit");
    assert_eq!(failure(reason).http_status, Some(413));
    let candidate = json!([[[[null, null, ["audio/wav", "bad"]]], "model"], 1]);
    let reason = code(decode_frames(&json!([[[[candidate]]]])));
    assert_eq!(reason, "aistudio_http_response_invalid");
    assert_eq!(failure(reason).http_status, Some(503));
}

#[test]
fn media_base64_must_be_canonical() {
    for data in ["iVBORw=", "iVBORw==\n", "iVBORx==", ""] {
        let body = json!({"contents": [{"parts": [{"inlineData": {"mimeType": "image/png", "data": data}}]}]});
        assert_eq!(
            code(build_wire(&body, "fixture")),
            "aistudio_http_media_base64_invalid",
            "{data:?}"
        );
    }
}

#[test]
fn generation_slots_match_the_playground_layout() {
    let config = generation_config(Some(&json!({"responseModalities": ["TEXT", "IMAGE"],
        "imageConfig": {"aspectRatio": "16:9"}, "temperature": 0.5})))
    .unwrap();
    assert_eq!(config[14], json!([2, 1]));
    assert_eq!(config[26], json!(["16:9", null]));
    assert_eq!(config[4], json!(0.5));
    assert_eq!(config[3], json!(8192));
    assert!(config[13].is_null());
    let speech = generation_config(Some(&json!({"responseModalities": ["AUDIO"],
        "speechConfig": {"voiceConfig": {"prebuiltVoiceConfig": {"voiceName": "Kore"}}}})))
    .unwrap();
    assert_eq!(speech[14], json!([3]));
    assert_eq!(speech[15], json!([[["Kore"]]]));
    assert!(speech[3].is_null());
    assert_eq!(
        generation_config(None).unwrap().as_array().unwrap().len(),
        14
    );
    for (source, expected) in [
        (
            json!({"candidateCount": 2}),
            "aistudio_http_option_unsupported",
        ),
        (
            json!({"responseSchema": {}}),
            "aistudio_http_option_unsupported",
        ),
        (json!({"maxOutputTokens": 0}), "aistudio_http_output_limit"),
        (json!({"temperature": 3}), "aistudio_http_config_invalid"),
        (
            json!({"responseModalities": ["AUDIO", "TEXT"]}),
            "aistudio_http_config_invalid",
        ),
        (
            json!({"imageConfig": {"aspectRatio": "1:1"}}),
            "aistudio_http_config_invalid",
        ),
    ] {
        assert_eq!(code(generation_config(Some(&source))), expected);
    }
}

#[test]
fn responses_need_a_terminal_frame_and_hide_thoughts() {
    let mut thought = vec![Value::Null; 12];
    thought.push(json!(true));
    let candidate = json!([[[[null, "answer"], thought], "model"], 1]);
    let root = json!([[[[candidate]]]]);
    let decoded = decode_frames(&root).unwrap();
    assert_eq!(
        decoded["candidates"][0]["content"]["parts"],
        json!([{"text": "answer"}])
    );
    assert_eq!(decoded["candidates"][0]["finishReason"], "STOP");
    let incomplete = json!([[[[[[[[null, "answer"]], "model"], null]]]]]);
    assert_eq!(
        code(decode_frames(&incomplete)),
        "aistudio_http_response_incomplete"
    );
    assert_eq!(parse_wire(")]}'\n[,1]").unwrap(), json!([null, 1]));
    assert_eq!(
        parse_wire("[1,,\"a,,b\",]").unwrap(),
        json!([1, null, "a,,b", null])
    );
    assert!(parse_wire("[] []").is_err());
}

#[test]
fn usage_counts_are_exact_or_unknown_through_the_gemini_parser() {
    let candidate = json!([[[[null, "answer"]], "model"], 1]);
    let decode = |stats: Value| decode_frames(&json!([[[[candidate], null, stats]]])).unwrap();
    for stats in [
        Value::Null,
        json!([]),
        json!([null, 2, 6]),
        json!([4, null, 6]),
        json!([4, 2]),
    ] {
        let decoded = decode(stats);
        assert!(decoded.get("usageMetadata").is_none());
        assert!(parse_generate_content_response(&decoded, "fixture")
            .unwrap()
            .usage
            .is_none());
    }
    let decoded = decode(json!([4.0, 2.0, 6.0]));
    assert_eq!(
        decoded["usageMetadata"],
        json!({
            "promptTokenCount": 4, "candidatesTokenCount": 2, "totalTokenCount": 6,
        })
    );
    let usage = parse_generate_content_response(&decoded, "fixture")
        .unwrap()
        .usage
        .unwrap();
    assert_eq!(
        (
            usage.prompt_tokens,
            usage.completion_tokens,
            usage.total_tokens
        ),
        (4, 2, 6)
    );
    let decoded = decode(json!([4, 0, 6, 0.0, null, null, null, null, null, 2.0]));
    assert_eq!(
        decoded["usageMetadata"]["candidatesTokenCount"].as_u64(),
        Some(0)
    );
    assert_eq!(
        decoded["usageMetadata"]["cachedContentTokenCount"].as_u64(),
        Some(0)
    );
    assert_eq!(
        decoded["usageMetadata"]["thoughtsTokenCount"].as_u64(),
        Some(2)
    );
}

#[test]
fn invalid_usage_is_not_coerced_or_forwarded() {
    let candidate = json!([[[[null, "answer"]], "model"], 1]);
    for stats in [
        json!({}),
        json!([-1, 2, 6]),
        json!([4, "2", 6]),
        json!([4, 2, 6.5]),
        json!([4, 2, 9_007_199_254_740_992_u64]),
        json!([4, 2, 6, false]),
        json!([4, 2, 6, null, null, null, null, null, null, -1]),
    ] {
        let root = json!([[[[candidate], null, stats]]]);
        assert_eq!(code(decode_frames(&root)), "aistudio_http_response_invalid");
    }
}

#[test]
fn equal_deltas_append_and_pcm_chunks_merge() {
    let frame = |text: &str, finish: Value| json!([[[[[[null, text]], "model"], finish]]]);
    let root = json!([[
        frame("ha", Value::Null),
        frame("ha", Value::Null),
        frame("!", json!(1))
    ]]);
    assert_eq!(
        decode_frames(&root).unwrap()["candidates"][0]["content"]["parts"][0]["text"],
        "haha!"
    );
    let pcm = |data: &str, finish: Value| {
        json!([[[
            [
                [[null, null, ["audio/L16;codec=pcm;rate=24000", data]]],
                "model"
            ],
            finish
        ]]])
    };
    let root = json!([[pcm("AAAA", Value::Null), pcm("AQEB", json!(1))]]);
    let decoded = decode_frames(&root).unwrap();
    let media = &decoded["candidates"][0]["content"]["parts"][0]["inlineData"];
    assert_eq!(
        STANDARD.decode(media["data"].as_str().unwrap()).unwrap(),
        [0, 0, 0, 1, 1, 1]
    );
}

#[tokio::test]
async fn pcm_is_wrapped_as_wav_without_an_encoder() {
    let response = json!({"candidates": [{"finishReason": "STOP", "content": {"role": "model",
        "parts": [{"inlineData": {"mimeType": "audio/L16;codec=pcm;rate=24000", "data": "AAAAAA=="}}]}}]});
    let wav = format_audio(response.clone(), Some((AudioFormat::Wav, None)))
        .await
        .unwrap();
    let media = &wav["candidates"][0]["content"]["parts"][0]["inlineData"];
    assert_eq!(media["mimeType"], "audio/wav");
    let bytes = STANDARD.decode(media["data"].as_str().unwrap()).unwrap();
    assert_eq!(
        (&bytes[..4], &bytes[8..12], bytes.len()),
        (&b"RIFF"[..], &b"WAVE"[..], 48)
    );
    assert_eq!(&bytes[24..28], &24000u32.to_le_bytes());
    let pcm = format_audio(response, Some((AudioFormat::Pcm, None)))
        .await
        .unwrap();
    assert_eq!(
        pcm["candidates"][0]["content"]["parts"][0]["inlineData"]["mimeType"],
        "audio/pcm;rate=24000;channels=1"
    );
}

#[test]
fn logging_context_is_reencoded_as_protobuf() {
    let encoded = logging_extension(&json!([null, "ab", true, 300, -1])).unwrap();
    let bytes = STANDARD.decode(encoded).unwrap();
    let mut expected = vec![0x12, 2, b'a', b'b', 0x18, 1, 0x20, 0xac, 0x02, 0x28];
    expected.extend([0xff; 9]);
    expected.push(0x01);
    assert_eq!(bytes, expected);
    assert_eq!(logging_extension(&json!([])).unwrap(), "");
    assert!(logging_extension(&json!([1.5])).is_err());
}

#[test]
fn only_fixed_https_destinations_are_admitted() {
    assert!(admit_for_test(
        "https://aistudio.google.com/prompts/new_chat"
    ));
    assert!(admit_for_test("https://www.google.com/js/bg/x.js"));
    for address in [
        "http://aistudio.google.com/",
        "https://aistudio.google.com:444/",
        "https://user@www.google.com/",
        "https://evil.example/",
        "https://accounts.google.com/",
    ] {
        assert!(!admit_for_test(address), "{address}");
    }
}

#[test]
fn native_replies_are_projected_without_forwarding_text() {
    assert_eq!(
        decode_for_test(Some(0), false, br#"{"ok":true,"proof":"!p"}"#),
        Ok("!p".into())
    );
    assert_eq!(
        code(decode_for_test(Some(2), false, b"")),
        "aistudio_http_worker_failed"
    );
    assert_eq!(
        code(decode_for_test(None, true, b"")),
        "aistudio_http_deadline_exceeded"
    );
    let timed_out = br#"{"ok":false,"timedOut":true}"#;
    assert_eq!(
        code(decode_for_test(Some(1), false, timed_out)),
        "aistudio_http_deadline_exceeded"
    );
    for (status, reply) in [
        (Some(0), &br#"{"ok":true,"proof":"no-bang"}"#[..]),
        (Some(1), br#"{"ok":false}"#),
        (Some(0), br#"{"ok":true}"#),
        (Some(0), b"not json"),
    ] {
        assert_eq!(
            code(decode_for_test(status, false, reply)),
            "aistudio_http_waa_failed"
        );
    }
}
