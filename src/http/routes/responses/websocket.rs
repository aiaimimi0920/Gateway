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
    let limit = state.config.max_body_responses_bytes;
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
        let outcome = crate::debug_audit::scope(trace.clone(), async {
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
                    send_error(&mut writer, &error.message).await?;
                    return Ok(true);
                }
            };
            let cursor_turn = cursor_connection.begin(&mut ctx);
            // Signal cancellation inside the pipeline and await failure settlement;
            // dropping an admission future here could strand a token reservation.
            let (cancel, cancelled) = tokio::sync::watch::channel(false);
            let pipeline = crate::pipeline::run_pipeline_cancellable(ctx, &state, cancelled);
            tokio::pin!(pipeline);
            let output = loop {
                tokio::select! {
                    output = &mut pipeline => break output,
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
                    send_error(&mut writer, "Expected Responses event stream").await?;
                    return Ok(true);
                }
                Err(error) => {
                    send_error(&mut writer, &error.message).await?;
                    return Ok(true);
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
        })
        .await;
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

pub(super) async fn send_error(
    writer: &mut futures::stream::SplitSink<WebSocket, Message>,
    message: &str,
) -> Result<(), ()> {
    let text = json!({"type":"error", "error":{"type":"invalid_request_error", "message":message}})
        .to_string();
    let captured = crate::debug_audit::current().map(|t| (t, text.clone()));
    tokio::time::timeout(Duration::from_secs(30), writer.send(Message::Text(text)))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())?;
    if let Some((t, text)) = captured {
        t.data("client", text.into());
    }
    Ok(())
}
