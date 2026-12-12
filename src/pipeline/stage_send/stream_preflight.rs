//! Normalize upstream bytes while preserving first-event failure and permit handling.
use super::*;
use futures::TryStreamExt;
#[path = "early_stream.rs"]
mod early_stream;

pub(super) async fn normalize(
    ctx: &PipelineContext,
    state: &Arc<AppState>,
    candidate: &crate::routing::candidate::RouteCandidate,
    candidate_index: usize,
    stream_response: UpstreamStreamingResponse,
    stream_started_at: Instant,
    attempt: PreparedAttempt,
) -> Result<(ByteStream, PreparedAttempt), AttemptError> {
    let PreparedAttempt {
        ref controller,
        ref route_policy_config,
        ref model,
        ..
    } = attempt;
    let observed_model = crate::protocol::lobsterai::virtual_model::observed_model(
        &attempt.effective_payload,
        model,
    );
    let native_events = stream_response.is_native_events();
    let mapped_http_chat = matches!(&stream_response, UpstreamStreamingResponse::Http(_))
        && ctx.canonical_req.endpoint_kind == EndpointKind::ChatCompletions
        && attempt.effective_payload.adapter == "openai_compatible"
        && attempt.reply_model != *model
        && !attempt
            .effective_payload
            .bridges_openai_text_endpoint_to_responses(ctx.canonical_req.endpoint_kind);
    let sensenova_responses = crate::protocol::sensenova::native_responses::selected(
        &attempt.effective_payload,
        ctx.canonical_req.endpoint_kind,
    );
    let sap_responses = crate::protocol::sap_aicore::native_responses::selected(
        &attempt.effective_payload,
        ctx.canonical_req.endpoint_kind,
    );
    let opencode_responses = crate::protocol::opencode::responses::selected(
        &attempt.effective_payload,
        ctx.canonical_req.endpoint_kind,
    );
    let needs_completion = matches!(&stream_response, UpstreamStreamingResponse::Native(_))
        || (matches!(&stream_response, UpstreamStreamingResponse::Http(_))
            && attempt.effective_payload.canonical_adapter() == "openai_compatible"
            && ctx.canonical_req.endpoint_kind == EndpointKind::Responses
            && !sensenova_responses
            && !sap_responses
            && !opencode_responses
            && !attempt
                .effective_payload
                .bridges_openai_responses_to_chat_completions(ctx.canonical_req.endpoint_kind));
    let lobster_messages = matches!(&stream_response, UpstreamStreamingResponse::Http(_))
        && crate::protocol::lobsterai::messages::selected(&attempt.effective_payload);
    let byte_stream: ByteStream = match stream_response {
        UpstreamStreamingResponse::NativeEvents(stream)
            if attempt.effective_payload.canonical_adapter()
                == "chatgpt_web_reverse_compatible"
                || crate::protocol::opencode::runtime::free_selected(
                    &attempt.effective_payload,
                    ctx.canonical_req.endpoint_kind,
                ) =>
        {
            Box::pin(crate::upstream::stream::tap_model_declaration(
                stream,
                model_observation::metadata(ctx, candidate, &observed_model),
                Arc::clone(global_gateway_metrics()),
                false,
            ))
        }
        UpstreamStreamingResponse::NativeEvents(stream)
        | UpstreamStreamingResponse::NativeEventsWithUsage { stream, .. } => {
            // WS transport validates terminal events itself, after exposing the
            // original failure event to the caller and before final settlement.
            stream
        }
        UpstreamStreamingResponse::Native(response) => {
            let stream = crate::upstream::stream::tap_model_declaration(
                response
                    .bytes_stream()
                    .map_err(|e| StreamError::NativeTransport(e.without_url())),
                model_observation::metadata(ctx, candidate, &observed_model),
                Arc::clone(global_gateway_metrics()),
                true,
            );
            Box::pin(stream)
        }
        UpstreamStreamingResponse::Bytes(stream) => {
            Box::pin(crate::upstream::stream::tap_model_declaration(
                stream.map_err(StreamError::Transport),
                model_observation::metadata(ctx, candidate, &observed_model),
                Arc::clone(global_gateway_metrics()),
                false,
            ))
        }
        UpstreamStreamingResponse::Http(response)
            if matches!(
                candidate.adapter.as_str(),
                "accio_compatible"
                    | "gemini_api_compatible"
                    | "bedrock_converse_compatible"
                    | "cohere_compatible"
            ) =>
        {
            let mut upstream = Box::pin(response.bytes_stream())
                as std::pin::Pin<
                    Box<dyn futures::Stream<Item = Result<bytes::Bytes, rquest::Error>> + Send>,
                >;

            let first = upstream.next().await;
            let first_chunk = match first {
                Some(Ok(chunk)) => chunk,
                Some(Err(err)) => {
                    let error =
                        crate::error::classify_network_error(&err, Some(&candidate.adapter));
                    attempt.provider_attempt_gate.observe_error(&error);
                    let failure_kind = classify_failure_kind(&error);
                    controller.on_failure(failure_kind);
                    observe_provider_failure_metric(
                        global_gateway_metrics().as_ref(),
                        &candidate.provider_account_id,
                        &model,
                        stream_started_at.elapsed().as_millis() as u64,
                        &error.message,
                    );
                    spawn_record_provider_failure(
                        ctx.started_at,
                        Arc::clone(state),
                        candidate.provider_account_id.clone(),
                        candidate.provider_credential_id.clone(),
                        route_policy_config.clone(),
                        error.message.clone(),
                    );
                    drop(attempt.permit);

                    if should_try_next_candidate(&error) {
                        warn!(
                            req_id = %ctx.req_id,
                            provider = %candidate.provider_account_id,
                            error = %error,
                            "candidate failed during generic tool-stream preflight; trying next"
                        );
                        return Err(AttemptError::Next(error));
                    } else {
                        return Err(AttemptError::Stop(error));
                    }
                }
                None => {
                    let error = GatewayError::server_error(
                        "Streaming adapter ended before any events were received",
                    )
                    .with_provider(candidate.adapter.as_str());
                    attempt.provider_attempt_gate.observe_error(&error);
                    let failure_kind = classify_failure_kind(&error);
                    controller.on_failure(failure_kind);
                    observe_provider_failure_metric(
                        global_gateway_metrics().as_ref(),
                        &candidate.provider_account_id,
                        &model,
                        stream_started_at.elapsed().as_millis() as u64,
                        &error.message,
                    );
                    spawn_record_provider_failure(
                        ctx.started_at,
                        Arc::clone(state),
                        candidate.provider_account_id.clone(),
                        candidate.provider_credential_id.clone(),
                        route_policy_config.clone(),
                        error.message.clone(),
                    );
                    drop(attempt.permit);

                    if should_try_next_candidate(&error) {
                        warn!(
                            req_id = %ctx.req_id,
                            provider = %candidate.provider_account_id,
                            error = %error,
                            "candidate returned an empty tool stream; trying next"
                        );
                        return Err(AttemptError::Next(error));
                    } else {
                        return Err(AttemptError::Stop(error));
                    }
                }
            };

            if let Some(error) = accio::detect_accio_provider_error(first_chunk.as_ref()) {
                attempt.provider_attempt_gate.observe_error(&error);
                let failure_kind = classify_failure_kind(&error);
                controller.on_failure(failure_kind);
                observe_provider_failure_metric(
                    global_gateway_metrics().as_ref(),
                    &candidate.provider_account_id,
                    &model,
                    stream_started_at.elapsed().as_millis() as u64,
                    &error.message,
                );
                spawn_record_provider_failure(
                    ctx.started_at,
                    Arc::clone(state),
                    candidate.provider_account_id.clone(),
                    candidate.provider_credential_id.clone(),
                    route_policy_config.clone(),
                    error.message.clone(),
                );
                drop(attempt.permit);

                if should_try_next_candidate(&error) {
                    warn!(
                        req_id = %ctx.req_id,
                        provider = %candidate.provider_account_id,
                        error = %error,
                        "streaming tool-adapter preflight failed; trying next"
                    );
                    return Err(AttemptError::Next(error));
                } else {
                    return Err(AttemptError::Stop(error));
                }
            }

            let replay =
                futures::stream::once(
                    async move { Ok::<bytes::Bytes, rquest::Error>(first_chunk) },
                )
                .chain(upstream);
            let replay = crate::upstream::stream::tap_model_declaration(
                replay,
                model_observation::metadata(ctx, candidate, &observed_model),
                Arc::clone(global_gateway_metrics()),
                true,
            );

            // 首包仍按原始 HTTP 错误分类；进入协议转换后才建立领域错误边界。
            if candidate.adapter == "cohere_compatible" {
                Box::pin(crate::protocol::cohere::native::translate(
                    replay.map_err(StreamError::Transport),
                    model.clone(),
                ))
            } else if candidate.adapter == "accio_compatible" {
                Box::pin(accio::translate_accio_stream_with_error(
                    replay.map_err(StreamError::Transport),
                    model.clone(),
                ))
            } else if candidate.adapter == "bedrock_converse_compatible" {
                // Reuse the full deterministic planner, including payload defaults and fingerprint rules.
                let plan = crate::upstream::client::UpstreamClient::build_request_plan(
                    &attempt.effective_payload,
                    &ctx.canonical_req,
                    model,
                    true,
                )
                .map_err(AttemptError::Stop)?;
                let scope = crate::protocol::bedrock_turn::continuation::Continuation::from_body(
                    plan.body.as_ref().ok_or_else(|| {
                        AttemptError::Stop(GatewayError::server_error(
                            "Missing Bedrock request body.",
                        ))
                    })?,
                    model,
                )
                .map_err(AttemptError::Stop)?;
                Box::pin(crate::protocol::bedrock_converse::translate_scoped(
                    replay.map_err(StreamError::Transport),
                    model.clone(),
                    Some(scope),
                ))
            } else {
                Box::pin(accio::translate_anthropic_like_stream_to_openai_with_error(
                    replay.map_err(StreamError::Transport),
                    model.clone(),
                ))
            }
        }
        UpstreamStreamingResponse::Http(response) if candidate.adapter == "grok_compatible" => {
            let stream = crate::upstream::stream::tap_model_declaration(
                response.bytes_stream(),
                model_observation::metadata(ctx, candidate, &observed_model),
                Arc::clone(global_gateway_metrics()),
                true,
            );
            Box::pin(
                grok::translate_grok_stream(stream, model.clone()).map_err(StreamError::Transport),
            )
        }
        UpstreamStreamingResponse::Http(response) => {
            let stream = crate::upstream::stream::tap_model_declaration(
                response.bytes_stream().map_err(StreamError::Transport),
                model_observation::metadata(ctx, candidate, &observed_model),
                Arc::clone(global_gateway_metrics()),
                true,
            );
            Box::pin(stream)
        }
    };
    let qwen_workspace =
        crate::protocol::qwen::workspace_api::owns_payload(&attempt.effective_payload);
    // This product owns raw admission and fixed error diagnostics; generic early replay must not
    // interpret or expose its first error frame before that guard sees it.
    let sensenova = crate::protocol::sensenova::owns_payload(&attempt.effective_payload);
    let amd_radeon = crate::protocol::amd_radeon::owns_payload(&attempt.effective_payload);
    let opencode = crate::protocol::opencode::owns_payload(&attempt.effective_payload);
    let luma_inference = crate::protocol::luma_inference::owns_payload(&attempt.effective_payload);
    let sap = crate::protocol::sap_aicore::owns_payload(&attempt.effective_payload);
    let commandcode = crate::protocol::commandcode::owns_payload(&attempt.effective_payload);
    let lobsterai = crate::protocol::lobsterai::owns_payload(&attempt.effective_payload);
    let quick_oauth = crate::protocol::quick_oauth::owns_payload(&attempt.effective_payload);
    // Native event transports own failure forwarding and terminal settlement.
    let byte_stream = if !native_events
        && !qwen_workspace
        && !sensenova
        && !amd_radeon
        && !opencode
        && !luma_inference
        && !sap
        && !commandcode
        && !lobsterai
        && !quick_oauth
        && candidate.payload.canonical_adapter() == "openai_compatible"
        && is_conversation_endpoint(ctx.canonical_req.endpoint_kind)
    {
        match early_stream::check_with_ttft_failover(
            byte_stream,
            early_stream::ttft_failover_timeout_for(ctx, candidate_index),
        )
        .await
        {
            Ok(stream) => stream,
            Err(error) => {
                attempt.provider_attempt_gate.observe_error(&error);
                if should_record_provider_failure(&error) {
                    controller.on_failure(classify_failure_kind(&error));
                    observe_provider_failure_metric(
                        global_gateway_metrics().as_ref(),
                        &candidate.provider_account_id,
                        model,
                        stream_started_at.elapsed().as_millis() as u64,
                        &error.message,
                    );
                    spawn_record_provider_failure(
                        ctx.started_at,
                        Arc::clone(state),
                        candidate.provider_account_id.clone(),
                        candidate.provider_credential_id.clone(),
                        route_policy_config.clone(),
                        error.message.clone(),
                    );
                }
                return Err(if should_try_next_candidate(&error) {
                    AttemptError::Next(error)
                } else {
                    AttemptError::Stop(error)
                });
            }
        }
    } else {
        byte_stream
    };
    // Preflight must observe raw event order before completion validation can
    // collapse a chunk containing both output and a later error into one Err.
    let byte_stream: ByteStream = if needs_completion {
        Box::pin(responses::require_responses_completion(byte_stream))
    } else {
        byte_stream
    };
    let byte_stream: ByteStream = if qwen_workspace {
        Box::pin(crate::protocol::qwen::workspace_stream::require_completion(
            byte_stream,
        ))
    } else {
        byte_stream
    };
    let byte_stream: ByteStream =
        if crate::protocol::minimax::owns_payload(&attempt.effective_payload) {
            Box::pin(crate::protocol::minimax::stream::require_completion(
                byte_stream,
            ))
        } else {
            byte_stream
        };
    let byte_stream: ByteStream = if luma_inference {
        Box::pin(crate::protocol::openai::chat_stream::require_completion(
            byte_stream,
            crate::protocol::luma_inference::stream_error,
        ))
    } else {
        byte_stream
    };
    let byte_stream: ByteStream = if crate::protocol::sensenova::native_messages::selected(
        &attempt.effective_payload,
        ctx.canonical_req.endpoint_kind,
    ) {
        Box::pin(crate::protocol::anthropic::native_stream::guard(
            byte_stream,
            attempt.reply_model.clone(),
            crate::protocol::sensenova::native_messages::stream_error,
            false,
        ))
    } else if sensenova_responses {
        Box::pin(crate::protocol::sensenova::native_responses::guard(
            byte_stream,
            attempt.reply_model.clone(),
        ))
    } else if sensenova {
        Box::pin(
            crate::protocol::openai::chat_stream::require_completion_with_reply_model(
                byte_stream,
                crate::protocol::sensenova::stream_error,
                attempt.reply_model.clone(),
            ),
        )
    } else {
        byte_stream
    };
    let byte_stream: ByteStream = if crate::protocol::amd_radeon::messages::selected(
        &attempt.effective_payload,
        ctx.canonical_req.endpoint_kind,
    ) {
        Box::pin(crate::protocol::anthropic::native_stream::guard(
            byte_stream,
            attempt.reply_model.clone(),
            crate::protocol::amd_radeon::messages::stream_error,
            false,
        ))
    } else if amd_radeon {
        Box::pin(
            crate::protocol::openai::chat_stream::require_completion_with_reply_model(
                byte_stream,
                crate::protocol::amd_radeon::stream_error,
                attempt.reply_model.clone(),
            ),
        )
    } else {
        byte_stream
    };
    let byte_stream = crate::protocol::opencode::headers::guard_stream(
        &attempt.effective_payload,
        ctx.canonical_req.endpoint_kind,
        byte_stream,
        &attempt.reply_model,
    );
    let byte_stream: ByteStream = if sap_responses {
        Box::pin(crate::protocol::sap_aicore::native_responses::guard(
            byte_stream,
            attempt.reply_model.clone(),
        ))
    } else if sap {
        Box::pin(
            crate::protocol::openai::chat_stream::require_completion_with_reply_model(
                byte_stream,
                crate::protocol::sap_aicore::stream_error,
                attempt.reply_model.clone(),
            ),
        )
    } else {
        byte_stream
    };
    let byte_stream: ByteStream =
        if commandcode && attempt.effective_payload.responses_path.is_some() {
            Box::pin(crate::protocol::commandcode::responses_stream::guard(
                byte_stream,
                attempt.reply_model.clone(),
            ))
        } else if crate::protocol::commandcode::messages::selected(&attempt.effective_payload) {
            Box::pin(crate::protocol::commandcode::messages_stream::guard(
                byte_stream,
                attempt.reply_model.clone(),
            ))
        } else if commandcode {
            Box::pin(
                crate::protocol::openai::chat_stream::require_completion_with_reply_model(
                    byte_stream,
                    crate::protocol::commandcode::stream_error,
                    attempt.reply_model.clone(),
                ),
            )
        } else {
            byte_stream
        };
    let byte_stream: ByteStream = if lobsterai {
        let byte_stream = if lobster_messages {
            crate::protocol::lobsterai::messages::translate(byte_stream, model.clone())
        } else {
            byte_stream
        };
        if crate::protocol::lobsterai::messages::selected(&attempt.effective_payload) {
            Box::pin(crate::protocol::lobsterai::stream::from_messages(
                byte_stream,
                Some(attempt.reply_model.clone()),
            ))
        } else {
            Box::pin(crate::protocol::lobsterai::stream::with_model(
                byte_stream,
                attempt.reply_model.clone(),
            ))
        }
    } else if mapped_http_chat
        && !sap
        && !sensenova
        && !amd_radeon
        && !commandcode
        && !luma_inference
        && !qwen_workspace
        && !crate::protocol::minimax::owns_payload(&attempt.effective_payload)
    {
        Box::pin(openai::chat_stream_model::project(
            byte_stream,
            attempt.reply_model.clone(),
        ))
    } else {
        byte_stream
    };
    Ok((byte_stream, attempt))
}
