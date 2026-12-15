use super::*;

#[cfg(feature = "line-aistudio-official")]
#[test]
fn gemini_image_edits_respect_target_model_origin_and_family_policy() {
    let model = "gemini-nano-banana-3";
    let mut request = make_request(ProtocolFamily::OpenAi, EndpointKind::ImagesEdits);
    request.requested_model = Some(model.into());
    request.raw_body = json!({"model":model});
    let mut candidate = make_candidate(GEMINI_GENERATE_CONTENT_FAMILY);
    candidate.payload.adapter = "gemini_api_modular_compatible".into();
    candidate.adapter = candidate.payload.adapter.clone();
    candidate.payload.base_url = "https://generativelanguage.googleapis.com/v1beta".into();
    candidate.model_alias = Some(model.into());
    candidate.upstream_model = Some(model.into());
    candidate.supported_protocol_families = vec![GEMINI_CANVAS_IMAGES_FAMILY.into()];
    assert_eq!(
        finalize_candidate_protocol_family(&mut candidate, &request),
        Some(false)
    );
    assert_eq!(candidate.protocol_family, GEMINI_CANVAS_IMAGES_FAMILY);
    for reason in [
        "blocked",
        "wrong_model",
        "wrong_origin",
        "other_provider",
        "extra_body",
        "browser",
        "wrong_auth",
        "missing_model",
        "fallback",
    ] {
        let mut invalid = candidate.clone();
        match reason {
            "blocked" => {
                invalid.supported_protocol_families = vec![GEMINI_GENERATE_CONTENT_FAMILY.into()]
            }
            "wrong_model" => invalid.upstream_model = Some("nano-banana-pro".into()),
            "wrong_origin" => invalid.payload.base_url = "https://example.invalid/v1beta".into(),
            "other_provider" => invalid.payload.adapter = "aistudio_web_reverse_compatible".into(),
            "extra_body" => invalid.payload.extra_body = Some([("n".into(), json!(2))].into()),
            "browser" => {
                invalid.payload.execution_mode = Some(ProviderExecutionMode::BrowserBacked)
            }
            "wrong_auth" => invalid.payload.auth_header_name = Some("authorization".into()),
            "missing_model" => invalid.upstream_model = None,
            _ => invalid.model_fallback_hop = 1,
        }
        assert_eq!(
            finalize_candidate_protocol_family(&mut invalid, &request),
            None,
            "{reason}"
        );
    }
    let mut legacy = candidate.clone();
    legacy.adapter = "gemini_web_reverse_modular_compatible".into();
    legacy.payload.adapter = legacy.adapter.clone();
    for key in ["mask", "background", "image_size", "aspect_ratio"] {
        request.raw_body[key] = json!("control");
        assert!(finalize_candidate_protocol_family(&mut legacy, &request).is_none());
        request.raw_body.as_object_mut().unwrap().remove(key);
    }
    request.raw_body["model"] = json!("legacy");
    request.requested_model = Some("legacy".into());
    assert_eq!(
        finalize_candidate_protocol_family(&mut legacy, &request),
        Some(false)
    );
    assert!(finalize_candidate_protocol_family(&mut candidate, &request).is_none());
}

#[test]
fn gemini_canvas_web_reverse_modular_supports_text_and_tts_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "gemini_canvas_web_reverse_compatible".to_string(),
        ..make_candidate("gemini_canvas").payload
    };
    for endpoint_kind in [
        EndpointKind::ChatCompletions,
        EndpointKind::Completions,
        EndpointKind::Messages,
        EndpointKind::Responses,
        EndpointKind::AudioSpeech,
    ] {
        let families =
            request_compatible_wire_protocol_families(&payload, endpoint_kind, "gemini_canvas");
        assert_eq!(families, vec![GEMINI_GENERATE_CONTENT_FAMILY.to_string()]);
    }
}

#[test]
fn gemini_canvas_program_web_reverse_modular_supports_text_tts_and_generation_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "gemini_canvas_program_web_reverse_compatible".to_string(),
        ..make_candidate("gemini_canvas").payload
    };

    for endpoint_kind in [
        EndpointKind::ChatCompletions,
        EndpointKind::Completions,
        EndpointKind::Messages,
        EndpointKind::Responses,
        EndpointKind::AudioSpeech,
    ] {
        let families =
            request_compatible_wire_protocol_families(&payload, endpoint_kind, "gemini_canvas");
        assert_eq!(families, vec![GEMINI_GENERATE_CONTENT_FAMILY.to_string()]);
    }

    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::ImagesGenerations,
            "gemini_canvas"
        ),
        vec![GEMINI_CANVAS_IMAGES_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::ImagesEdits,
            "gemini_canvas"
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::MusicGenerations,
            "gemini_canvas"
        ),
        vec![GEMINI_CANVAS_MUSIC_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::VideosGenerations,
            "gemini_canvas"
        ),
        vec![GEMINI_CANVAS_VIDEOS_FAMILY.to_string()]
    );
}

#[test]
fn gemini_api_modular_supports_cross_family_text_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "gemini_api_modular_compatible".to_string(),
        ..make_candidate("gemini_generate_content").payload
    };
    for endpoint_kind in [
        EndpointKind::ChatCompletions,
        EndpointKind::Completions,
        EndpointKind::Messages,
        EndpointKind::Responses,
    ] {
        let families = request_compatible_wire_protocol_families(
            &payload,
            endpoint_kind,
            "gemini_generate_content",
        );
        assert_eq!(families, vec![GEMINI_GENERATE_CONTENT_FAMILY.to_string()]);
    }
}

#[test]
fn gemini_api_modular_supports_media_and_tts_endpoint_families() {
    let payload = ProviderAccountPayload {
        adapter: "gemini_api_modular_compatible".to_string(),
        ..make_candidate("gemini_generate_content").payload
    };
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::AudioSpeech,
            "gemini_generate_content",
        ),
        vec![GEMINI_GENERATE_CONTENT_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::ImagesGenerations,
            "gemini_generate_content",
        ),
        vec![GEMINI_CANVAS_IMAGES_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::MusicGenerations,
            "gemini_generate_content",
        ),
        vec![GEMINI_CANVAS_MUSIC_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::VideosGenerations,
            "gemini_generate_content",
        ),
        vec![GEMINI_CANVAS_VIDEOS_FAMILY.to_string()]
    );
}

#[test]
fn aistudio_web_reverse_supports_cross_family_text_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "aistudio_web_reverse_compatible".to_string(),
        ..make_candidate("gemini_generate_content").payload
    };
    for endpoint_kind in [
        EndpointKind::ChatCompletions,
        EndpointKind::Completions,
        EndpointKind::Messages,
        EndpointKind::Responses,
    ] {
        let families = request_compatible_wire_protocol_families(
            &payload,
            endpoint_kind,
            "gemini_generate_content",
        );
        assert_eq!(families, vec![GEMINI_GENERATE_CONTENT_FAMILY.to_string()]);
    }
}

#[test]
fn aistudio_web_reverse_supports_embeddings_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "aistudio_web_reverse_compatible".to_string(),
        ..make_candidate("gemini_generate_content").payload
    };
    let families = request_compatible_wire_protocol_families(
        &payload,
        EndpointKind::Embeddings,
        "gemini_generate_content",
    );
    assert_eq!(families, vec![OPENAI_EMBEDDINGS_FAMILY.to_string()]);
}

#[test]
fn aistudio_web_reverse_supports_audio_speech_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "aistudio_web_reverse_compatible".to_string(),
        ..make_candidate("gemini_generate_content").payload
    };
    let families = request_compatible_wire_protocol_families(
        &payload,
        EndpointKind::AudioSpeech,
        "gemini_generate_content",
    );
    assert_eq!(families, vec![OPENAI_AUDIO_SPEECH_FAMILY.to_string()]);
}

#[test]
fn aistudio_web_reverse_supports_image_generation_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "aistudio_web_reverse_compatible".to_string(),
        ..make_candidate("gemini_generate_content").payload
    };
    let families = request_compatible_wire_protocol_families(
        &payload,
        EndpointKind::ImagesGenerations,
        "gemini_generate_content",
    );
    assert_eq!(families, vec![GEMINI_GENERATE_CONTENT_FAMILY.to_string()]);
}

#[test]
fn gemini_web_reverse_modular_supports_legacy_mixed_lane_tts_and_media_ingress() {
    let payload = ProviderAccountPayload {
        adapter: "gemini_web_reverse_modular_compatible".to_string(),
        ..make_candidate("gemini_web_chat").payload
    };

    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::AudioSpeech,
            "gemini_web_chat",
        ),
        vec![GEMINI_GENERATE_CONTENT_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::ImagesGenerations,
            "gemini_web_chat",
        ),
        vec![GEMINI_CANVAS_IMAGES_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::ImagesEdits,
            "gemini_web_chat",
        ),
        vec![GEMINI_CANVAS_IMAGES_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::MusicGenerations,
            "gemini_web_chat",
        ),
        vec![GEMINI_CANVAS_MUSIC_FAMILY.to_string()]
    );
    assert_eq!(
        request_compatible_wire_protocol_families(
            &payload,
            EndpointKind::VideosGenerations,
            "gemini_web_chat",
        ),
        vec![GEMINI_CANVAS_VIDEOS_FAMILY.to_string()]
    );
}
