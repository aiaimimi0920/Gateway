use super::*;
use serde_json::json;

fn make_request(messages: Vec<CanonicalMessage>) -> CanonicalRelayRequest {
    CanonicalRelayRequest {
        protocol_family: ProtocolFamily::OpenAi,
        endpoint_kind: EndpointKind::ChatCompletions,
        requested_model: Some("gpt-4o".to_string()),
        stream: false,
        messages,
        tools: vec![],
        tool_choice: None,
        reasoning: None,
        metadata: None,
        raw_body: json!({}),
        previous_response_id: None,
        explicit_session_key: None,
        extra: HashMap::new(),
    }
}

fn text_msg(role: MessageRole, text: &str) -> CanonicalMessage {
    CanonicalMessage {
        role,
        content: vec![ContentPart::Text {
            text: text.to_string(),
        }],
        name: None,
        tool_call_id: None,
        tool_calls: vec![],
    }
}

#[test]
fn roundtrip_endpoint_kind() {
    let cases = [
        (EndpointKind::ChatCompletions, r#""chat_completions""#),
        (EndpointKind::Completions, r#""completions""#),
        (EndpointKind::Embeddings, r#""embeddings""#),
        (EndpointKind::ImagesGenerations, r#""images_generations""#),
        (EndpointKind::ImagesEdits, r#""images_edits""#),
        (EndpointKind::MusicGenerations, r#""music_generations""#),
        (EndpointKind::VideosGenerations, r#""videos_generations""#),
        (
            EndpointKind::AudioTranscriptions,
            r#""audio_transcriptions""#,
        ),
        (EndpointKind::AudioSpeech, r#""audio_speech""#),
        (EndpointKind::Messages, r#""messages""#),
        (EndpointKind::Responses, r#""responses""#),
        (EndpointKind::Search, r#""search""#),
        (EndpointKind::Fetch, r#""fetch""#),
        (EndpointKind::ResearchCreate, r#""research_create""#),
        (EndpointKind::ResearchList, r#""research_list""#),
        (EndpointKind::ResearchGet, r#""research_get""#),
        (EndpointKind::CreditsBalance, r#""credits_balance""#),
    ];
    for (kind, expected_json) in cases {
        let json = serde_json::to_string(&kind).unwrap();
        assert_eq!(json, expected_json);
        let decoded: EndpointKind = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, kind);
    }
}

#[test]
fn roundtrip_message_role() {
    let cases = [
        (MessageRole::System, r#""system""#),
        (MessageRole::User, r#""user""#),
        (MessageRole::Assistant, r#""assistant""#),
        (MessageRole::Tool, r#""tool""#),
    ];
    for (role, expected_json) in cases {
        let json = serde_json::to_string(&role).unwrap();
        assert_eq!(json, expected_json);
        let decoded: MessageRole = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, role);
    }
}

#[test]
fn roundtrip_content_part_text() {
    let part = ContentPart::Text {
        text: "hello world".to_string(),
    };
    let json = serde_json::to_string(&part).unwrap();
    assert!(json.contains(r#""type":"text""#));
    let decoded: ContentPart = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.as_text(), Some("hello world"));
}

#[test]
fn roundtrip_content_part_image_url() {
    let part = ContentPart::ImageUrl {
        image_url: "https://example.com/img.png".to_string(),
        detail: Some("high".to_string()),
    };
    let json = serde_json::to_string(&part).unwrap();
    assert!(json.contains(r#""type":"image_url""#));
    let decoded: ContentPart = serde_json::from_str(&json).unwrap();
    let ContentPart::ImageUrl { image_url, detail } = decoded else {
        panic!("round-tripped content must remain an image URL");
    };
    assert_eq!(image_url, "https://example.com/img.png");
    assert_eq!(detail.as_deref(), Some("high"));
}

#[test]
fn roundtrip_chat_request_preserves_message_roles_and_text() {
    let req = make_request(vec![
        text_msg(MessageRole::System, "You are a helpful assistant."),
        text_msg(MessageRole::User, "Hello!"),
    ]);
    let json = serde_json::to_string(&req).unwrap();
    let decoded: CanonicalRelayRequest = serde_json::from_str(&json).unwrap();
    let messages: Vec<_> = decoded
        .messages
        .iter()
        .map(|message| (message.role, message.text_content()))
        .collect();
    assert_eq!(
        messages,
        [
            (
                MessageRole::System,
                "You are a helpful assistant.".to_string()
            ),
            (MessageRole::User, "Hello!".to_string())
        ]
    );
    assert_eq!(decoded.protocol_family, ProtocolFamily::OpenAi);
    assert_eq!(decoded.endpoint_kind, EndpointKind::ChatCompletions);
    assert_eq!(decoded.requested_model.as_deref(), Some("gpt-4o"));
    assert!(!decoded.stream);
}

#[test]
fn roundtrip_token_usage_default() {
    let usage = TokenUsage::default();
    let json = serde_json::to_string(&usage).unwrap();
    let decoded: TokenUsage = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.prompt_tokens, 0);
    assert_eq!(decoded.completion_tokens, 0);
    assert_eq!(decoded.total_tokens, 0);
}

#[test]
fn roundtrip_stream_chunk() {
    let chunk = StreamChunk {
        delta_text: Some("delta".to_string()),
        delta_tool_call: None,
        model: Some("gpt-4o".to_string()),
        usage: None,
        finish_reason: None,
    };
    let json = serde_json::to_string(&chunk).unwrap();
    let decoded: StreamChunk = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.delta_text.as_deref(), Some("delta"));
    assert_eq!(decoded.model.as_deref(), Some("gpt-4o"));
}

#[test]
fn messages_text_joins_all_text_parts() {
    let req = make_request(vec![
        text_msg(MessageRole::System, "System prompt."),
        text_msg(MessageRole::User, "User message."),
        text_msg(MessageRole::Assistant, "Assistant reply."),
    ]);
    let text = req.messages_text();
    assert_eq!(text, "System prompt.\nUser message.\nAssistant reply.");
    assert_eq!(req.messages_non_whitespace_byte_len(), text.len());
}

#[test]
fn messages_text_skips_non_text_parts() {
    let msg = CanonicalMessage {
        role: MessageRole::User,
        content: vec![
            ContentPart::Text {
                text: "before".to_string(),
            },
            ContentPart::Json {
                value: json!({"key": "val"}),
            },
            ContentPart::Text {
                text: "after".to_string(),
            },
        ],
        name: None,
        tool_call_id: None,
        tool_calls: vec![],
    };
    let req = make_request(vec![msg]);
    assert_eq!(req.messages_text(), "before\nafter");
    assert_eq!(
        req.messages_non_whitespace_byte_len(),
        "before\nafter".len()
    );
}

#[test]
fn messages_byte_count_ignores_whitespace_only_without_removing_it_from_text() {
    let req = make_request(vec![]);
    assert_eq!(req.messages_text(), "");
    assert_eq!(req.messages_non_whitespace_byte_len(), 0);
    let ws = make_request(vec![text_msg(MessageRole::User, "  \n\t ")]);
    assert_eq!(ws.messages_text(), "  \n\t ");
    assert_eq!(ws.messages_non_whitespace_byte_len(), 0);
}

#[test]
fn system_message_finds_first_system() {
    let req = make_request(vec![
        text_msg(MessageRole::User, "Hello?"),
        text_msg(MessageRole::System, "Be concise."),
        text_msg(MessageRole::System, "Use another style."),
    ]);
    assert_eq!(req.system_message(), Some("Be concise."));
}

#[test]
fn system_message_returns_none_when_absent() {
    let req = make_request(vec![text_msg(MessageRole::User, "Hello?")]);
    assert_eq!(req.system_message(), None);
}

#[test]
fn system_message_returns_none_for_non_text_system_content() {
    let msg = CanonicalMessage {
        role: MessageRole::System,
        content: vec![ContentPart::Json {
            value: json!({"instructions": "be brief"}),
        }],
        name: None,
        tool_call_id: None,
        tool_calls: vec![],
    };
    let req = make_request(vec![msg]);
    assert_eq!(req.system_message(), None);
}

#[test]
fn extra_field_round_trips_arbitrary_json() {
    let mut extra = HashMap::new();
    extra.insert("temperature".to_string(), json!(0.7));
    extra.insert("top_p".to_string(), json!(0.9));
    extra.insert(
        "vendor_flag".to_string(),
        json!({"nested": true, "count": 3}),
    );

    let mut req = make_request(vec![text_msg(MessageRole::User, "hi")]);
    req.extra = extra.clone();

    let json = serde_json::to_string(&req).unwrap();
    let decoded: CanonicalRelayRequest = serde_json::from_str(&json).unwrap();

    assert_eq!(decoded.extra["temperature"], json!(0.7));
    assert_eq!(decoded.extra["top_p"], json!(0.9));
    assert_eq!(
        decoded.extra["vendor_flag"],
        json!({"nested": true, "count": 3})
    );
}

#[test]
fn extra_field_defaults_to_empty_map_when_absent() {
    let json_str = r#"{
        "protocol_family": "open_ai",
        "endpoint_kind": "chat_completions",
        "requested_model": null,
        "stream": false,
        "messages": [],
        "tools": [],
        "tool_choice": null,
        "reasoning": null,
        "metadata": null,
        "raw_body": {},
        "previous_response_id": null,
        "explicit_session_key": null
    }"#;
    let decoded: CanonicalRelayRequest = serde_json::from_str(json_str).unwrap();
    assert!(decoded.extra.is_empty());
}

#[test]
fn text_content_joins_text_parts_only() {
    let msg = CanonicalMessage {
        role: MessageRole::User,
        content: vec![
            ContentPart::Text {
                text: "part one".to_string(),
            },
            ContentPart::Raw {
                value: json!("ignored"),
            },
            ContentPart::Text {
                text: "part two".to_string(),
            },
        ],
        name: None,
        tool_call_id: None,
        tool_calls: vec![],
    };
    assert_eq!(msg.text_content(), "part one\npart two");
}

#[test]
fn text_content_empty_for_no_content() {
    let msg = CanonicalMessage {
        role: MessageRole::User,
        content: vec![],
        name: None,
        tool_call_id: None,
        tool_calls: vec![],
    };
    assert_eq!(msg.text_content(), "");
}

#[test]
fn as_text_returns_str_for_text_variant() {
    let part = ContentPart::Text {
        text: "hello".to_string(),
    };
    assert_eq!(part.as_text(), Some("hello"));
}

#[test]
fn as_text_returns_none_for_other_variants() {
    let image = ContentPart::ImageUrl {
        image_url: "http://x.com/img.jpg".to_string(),
        detail: None,
    };
    let json_part = ContentPart::Json { value: json!(42) };
    let raw = ContentPart::Raw { value: json!(null) };
    assert_eq!(image.as_text(), None);
    assert_eq!(json_part.as_text(), None);
    assert_eq!(raw.as_text(), None);
}

#[test]
fn raw_audio_upload_preserves_original_bytes_and_rebuilds_only_for_new_model() {
    use crate::protocol::canonical::audio::{
        lookup_prepared_raw_body, register_raw_audio_upload, RAW_AUDIO_UPLOAD_ID_KEY,
    };
    use crate::upstream::openai_compatible_common::{
        build_audio_transcription_request_body, decode_raw_request_body,
    };

    let raw_multipart = bytes::Bytes::from_static(
        b"--orig\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nwhisper-1\r\n--orig\r\nContent-Disposition: form-data; name=\"file\"; filename=\"clip.wav\"\r\nContent-Type: audio/wav\r\n\r\nRIFFDATA\r\n--orig--\r\n",
    );
    let offset = raw_multipart
        .windows(8)
        .position(|w| w == b"RIFFDATA")
        .expect("RIFFDATA payload slice");
    let file_slice = raw_multipart.slice(offset..offset + 8);
    assert_eq!(file_slice.as_ref(), b"RIFFDATA");

    let guard = register_raw_audio_upload(RawAudioUpload {
        raw_body_bytes: Some(raw_multipart.clone()),
        raw_content_type: Some("multipart/form-data; boundary=orig".to_string()),
        original_model: Some("whisper-1".to_string()),
        original_field_count: 2,
        file_bytes: file_slice,
        file_name: Some("clip.wav".to_string()),
        mime_type: "audio/wav".to_string(),
    });

    let mut req = make_request(vec![text_msg(MessageRole::User, "transcribe clip.wav")]);
    req.endpoint_kind = EndpointKind::AudioTranscriptions;
    req.requested_model = Some("whisper-1".to_string());
    req.raw_body = json!({
        "model": "whisper-1",
        "file": {
            "file_name": "clip.wav",
            "mime_type": "audio/wav",
            RAW_AUDIO_UPLOAD_ID_KEY: guard.scope_id(),
        }
    });

    assert!(req.raw_audio_upload().is_some());
    let passthrough_desc = build_audio_transcription_request_body(&req, "whisper-1").unwrap();
    assert!(passthrough_desc.get("__gateway_raw_body_base64").is_none());
    let (ct, decoded_bytes) = decode_raw_request_body(&passthrough_desc).unwrap();
    assert_eq!(ct, "multipart/form-data; boundary=orig");
    assert_eq!(decoded_bytes, raw_multipart);
    assert_eq!(decoded_bytes.as_ptr(), raw_multipart.as_ptr());

    let rebuilt_desc = build_audio_transcription_request_body(&req, "whisper-large-v3").unwrap();
    assert!(rebuilt_desc.get("__gateway_raw_body_base64").is_none());
    let (rebuilt_ct, rebuilt_bytes) = decode_raw_request_body(&rebuilt_desc).unwrap();
    assert!(rebuilt_ct.starts_with("multipart/form-data; boundary=gw-audio-"));
    let rebuilt_str = String::from_utf8_lossy(&rebuilt_bytes);
    assert!(rebuilt_str.contains("whisper-large-v3"));
    assert!(rebuilt_str.contains("RIFFDATA"));

    drop(guard);
    assert!(req.raw_audio_upload().is_none());
    assert!(lookup_prepared_raw_body(&passthrough_desc).is_none());
}
