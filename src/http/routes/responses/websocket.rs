//! Serial Responses WS turns: per-create governance, bounded frames and cancellation.
use super::*;
use crate::protocol::codex_wire::NativeRequestWire;
use crate::upstream::client::NativeResponsesSocket;
use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    http::Uri,
};
use futures::{SinkExt, StreamExt};
use serde_json::json;
use std::time::Duration;

struct Handshake {
    debug: Option<Arc<crate::debug_audit::Hub>>,
    headers: HeaderMap,
    header_order: Vec<String>,
}

pub(crate) async fn handle_websocket(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    Query(query): Query<HashMap<String, String>>,
    uri: Uri,
    mut headers: HeaderMap,
    client_request_id: Option<axum::Extension<crate::http::native_json::ClientRequestId>>,
    debug: Option<axum::Extension<Arc<crate::debug_audit::Hub>>>,
    ws: WebSocketUpgrade,
) -> Result<Response, GatewayError> {
    if uri.query().is_some_and(|q| q.len() > 8192) {
        return Err(GatewayError::bad_request("Request query too large"));
    }
    let from_client = client_request_id
        .map(|axum::Extension(id)| id.0)
        .unwrap_or_else(|| headers.contains_key("x-request-id"));
    let header_order = crate::http::native_json::native_header_order(&headers, from_client);
    if !from_client {
        headers.remove("x-request-id");
    }
    crate::http::native_session::normalize_headers(&mut headers)?;
    // Authenticate before upgrade, then authenticate again on every create so a
    // long-lived socket is not a permanent authorization grant.
    let mut ctx = prepare_context(
        json!({"input":[]}),
        token.clone(),
        query.clone(),
        &headers,
        &state,
    )?;
    crate::pipeline::stage_auth::run(&mut ctx, &state).await?;
    let limit = state
        .config
        .max_body_responses_bytes
        .min(state.config.max_request_body_bytes);
    Ok(ws
        .max_message_size(limit)
        .max_frame_size(limit)
        .on_upgrade(move |socket| async move {
            let handshake = Handshake {
                debug: debug.map(|v| v.0),
                headers,
                header_order,
            };
            let _ = serve(socket, state, token, query, uri, handshake).await;
        })
        .into_response())
}

async fn serve(
    socket: WebSocket,
    state: Arc<AppState>,
    token: Option<String>,
    query: HashMap<String, String>,
    uri: Uri,
    handshake: Handshake,
) -> Result<(), ()> {
    let (mut writer, mut reader) = socket.split();
    let upstream = NativeResponsesSocket::default();
    let mut cursor_connection = super::cursor_websocket::Connection::new();
    loop {
        let next = tokio::time::timeout(Duration::from_secs(300), reader.next()).await;
        let text = match next {
            Ok(Some(Ok(Message::Text(text)))) => text,
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {
                tokio::time::timeout(Duration::from_secs(30), writer.flush())
                    .await
                    .map_err(|_| ())?
                    .map_err(|_| ())?;
                continue;
            }
            _ => return Ok(()),
        };
        let trace = handshake
            .debug
            .as_ref()
            .and_then(|hub| crate::debug_audit::Trace::start(hub, &handshake.headers, &uri, "WS"));
        let meter = crate::traffic::Meter::websocket(&state, text.len());
        let turn = crate::debug_audit::scope(trace.clone(), async {
            crate::debug_audit::ws_frame("entry", &text);
            let ctx = prepare_turn(
                &text,
                &state,
                token.clone(),
                query.clone(),
                &uri,
                &handshake,
                upstream.clone(),
            );
            let mut ctx = match ctx {
                Ok(ctx) => ctx,
                Err(error) => {
                    send_error(&mut writer, &error).await?;
                    return Ok(true);
                }
            };
            let cursor_turn = cursor_connection.begin(&mut ctx);
            // Signal cancellation inside the pipeline and await failure settlement;
            // dropping an admission future here could strand a token reservation.
            let (cancel, cancelled) = tokio::sync::watch::channel(false);
            let pipeline = crate::pipeline::run_pipeline_cancellable(ctx, &state, cancelled);
            tokio::pin!(pipeline);
            let mut heartbeat = heartbeat();
            let output = loop {
                tokio::select! {
                    output = &mut pipeline => break output,
                    _ = heartbeat.tick() => {
                        if ping(&mut writer).await.is_err() {
                            let _ = cancel.send(true);
                            let _ = pipeline.await;
                            return Ok(false);
                        }
                    }
                    message = reader.next() => {
                        if !control(&mut writer, message).await {
                            let _ = cancel.send(true);
                            let _ = pipeline.await;
                            return Ok(false);
                        }
                    }
                }
            };
            let stream = match output {
                Ok(PipelineOutput::Sse(stream)) => stream,
                Ok(_) => {
                    send_error(
                        &mut writer,
                        &GatewayError::server_error("Expected Responses event stream"),
                    )
                    .await?;
                    return Ok(true);
                }
                Err(error) => {
                    send_error(&mut writer, &error).await?;
                    return Ok(error.code.as_deref() != Some("websocket_reconnect_required"));
                }
            };
            super::websocket_delivery::relay(
                &mut writer,
                &mut reader,
                stream,
                cursor_turn,
                &mut cursor_connection,
            )
            .await?;
            Ok::<_, ()>(true)
        });
        let outcome = meter.scope(turn).await;
        if outcome == Ok(true) {
            meter.finish("completed");
        }
        if outcome != Ok(true) {
            if let Some(t) = trace {
                t.issue("websocket_interrupted");
            }
            return outcome.map(|_| ());
        }
    }
}

fn prepare_turn(
    text: &str,
    state: &Arc<AppState>,
    token: Option<String>,
    query: HashMap<String, String>,
    uri: &Uri,
    handshake: &Handshake,
    upstream: NativeResponsesSocket,
) -> Result<PipelineContext, GatewayError> {
    let mut body = crate::http::native_json_decode::decode(text.as_bytes())
        .map_err(|_| GatewayError::bad_request("Invalid Responses WebSocket JSON"))?;
    if body["type"] != "response.create"
        || body.get("stream").is_some_and(|value| value != true)
        || body.get("background").is_some()
    {
        return Err(GatewayError::bad_request(
            "Expected response.create without background or stream=false",
        ));
    }
    if !body["previous_response_id"].is_null()
        && !body["previous_response_id"].as_str().is_some_and(|id| {
            !id.is_empty() && id.len() <= 256 && id.bytes().all(|b| b.is_ascii_graphic())
        })
    {
        return Err(GatewayError::bad_request("Invalid previous_response_id"));
    }
    super::cursor_websocket::project_body(&mut body);
    let mut ctx = prepare_context(body, token, query, &handshake.headers, state)?;
    ctx.stream = true;
    ctx.canonical_req.stream = true;
    ctx.native_wire = Some(Arc::new(NativeRequestWire {
        native_session: None,
        compact: false,
        websocket: Some(upstream),
        connection: None,
        body: bytes::Bytes::copy_from_slice(text.as_bytes()),
        query: uri.query().map(str::to_owned),
        client_request_id: handshake.headers.contains_key("x-request-id"),
        header_order: handshake.header_order.clone(),
    }));
    Ok(ctx)
}

pub(super) async fn control(
    writer: &mut futures::stream::SplitSink<WebSocket, Message>,
    message: Option<Result<Message, axum::Error>>,
) -> bool {
    if matches!(message, Some(Ok(Message::Ping(_) | Message::Pong(_)))) {
        return matches!(
            tokio::time::timeout(Duration::from_secs(30), writer.flush()).await,
            Ok(Ok(()))
        );
    }
    // This serial lane does not buffer concurrent creates or silently replay
    // cancellations. Any close, binary frame or overlapping create ends the turn.
    false
}

// Keep the downstream proxy alive during quiet turns, without creating or replaying a request.
pub(super) fn heartbeat() -> tokio::time::Interval {
    let period = Duration::from_secs(120);
    let mut timer = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    timer
}

pub(super) async fn ping(
    writer: &mut futures::stream::SplitSink<WebSocket, Message>,
) -> Result<(), ()> {
    tokio::time::timeout(
        Duration::from_secs(30),
        writer.send(Message::Ping(Vec::new())),
    )
    .await
    .map_err(|_| ())?
    .map_err(|_| ())
}

fn error_frame(error: &GatewayError) -> serde_json::Value {
    let status = error.public_status().as_u16();
    let kind = match status {
        401 => "authentication_error",
        403 => "permission_error",
        409 => "conflict_error",
        429 => "rate_limit_error",
        400..=499 => "invalid_request_error",
        _ => "server_error",
    };
    let code = error
        .code
        .as_deref()
        .filter(|code| {
            matches!(
                *code,
                "responses_native_mode_required"
                    | "unsupported_reasoning_effort"
                    | "conflicting_reasoning_modes"
                    | "responses_native_tools_required"
                    | "websocket_reconnect_required"
                    | "previous_response_not_found"
                    | "native_stream_interrupted"
                    | "model_not_found"
                    | "insufficient_quota"
                    | "rate_limit_exceeded"
                    | "invalid_api_key"
            )
        })
        .unwrap_or(kind);
    json!({"type":"error", "status":status, "error":{"type":kind,"code":code,
        "message":crate::error::sanitize_provider_error_message(&error.message)}})
}

pub(super) async fn send_error(
    writer: &mut futures::stream::SplitSink<WebSocket, Message>,
    error: &GatewayError,
) -> Result<(), ()> {
    send_text(writer, error_frame(error).to_string()).await?;
    if let Some(meter) = crate::traffic::current() {
        meter.ws_error(error.public_status().as_u16());
    }
    Ok(())
}

pub(super) async fn send_text(
    writer: &mut futures::stream::SplitSink<WebSocket, Message>,
    text: String,
) -> Result<(), ()> {
    let len = text.len();
    let captured = crate::debug_audit::current().map(|t| (t, text.clone()));
    tokio::time::timeout(Duration::from_secs(30), writer.send(Message::Text(text)))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())?;
    if let Some(meter) = crate::traffic::current() {
        meter.delivered(len);
    }
    if let Some((t, text)) = captured {
        t.data("client", text.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_modes_ws_status_and_safe_codes_are_not_flattened() {
        let conflict = error_frame(
            &GatewayError::conflict("reconnect").with_code("websocket_reconnect_required"),
        );
        assert_eq!(conflict["status"], 409);
        assert_eq!(conflict["error"]["code"], "websocket_reconnect_required");
        let limited = error_frame(
            &GatewayError::rate_limited("Authorization: Bearer fixture_private_token", 1000)
                .with_code("fixture_private_code"),
        );
        assert_eq!(limited["status"], 429);
        assert_eq!(limited["error"]["type"], "rate_limit_error");
        assert!(!limited.to_string().contains("fixture_private"));
        let interrupted = error_frame(
            &GatewayError::service_unavailable("interrupted")
                .with_code("native_stream_interrupted"),
        );
        assert_eq!(interrupted["status"], 503);
        assert_eq!(interrupted["error"]["type"], "server_error");
    }

    #[tokio::test(start_paused = true)]
    async fn codex_modes_heartbeat_is_delayed_and_does_not_burst() {
        let mut timer = heartbeat();
        let start = tokio::time::Instant::now();
        assert_eq!(timer.tick().await - start, Duration::from_secs(120));
        tokio::time::advance(Duration::from_secs(400)).await;
        timer.tick().await;
        assert!(timer.tick().await > start + Duration::from_secs(520));
    }
}
