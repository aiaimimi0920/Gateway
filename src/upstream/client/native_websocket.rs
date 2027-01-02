//! One upstream socket per downstream connection; each create still runs the pipeline.
use super::*;
use futures::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tokio_tungstenite_native::tungstenite::Message;

type Socket = dial::Socket;
#[derive(Clone, Copy)]
struct TurnAuthority {
    identity: [u8; 32],
    allow_automatic: bool,
}

struct Connection {
    binding: [u8; 32],
    authority: [u8; 32],
    completed: Option<continuation::Completed>,
    socket: Socket,
}

/// No background relay or unbounded queue. A cancelled generation owns and drops
/// its socket; only a terminal response returns it to this connection-local slot.
#[derive(Clone, Default)]
pub(crate) struct NativeResponsesSocket(
    Arc<tokio::sync::Mutex<Option<Connection>>>,
    Arc<std::sync::OnceLock<reqwest::Client>>,
    // Per-create, set only after authentication, route and credential selection.
    Option<TurnAuthority>,
);

impl NativeResponsesSocket {
    pub(crate) fn authorize(
        &mut self,
        authority: [u8; 32],
        body: &Value,
        allow_automatic: bool,
    ) -> Result<(), GatewayError> {
        let slot = self.0.try_lock().map_err(|_| reconnect())?;
        if slot.as_ref().is_some_and(|c| c.authority != authority) {
            return Err(reconnect());
        }
        continuation::validate(body, slot.as_ref().and_then(|c| c.completed.as_ref()))?;
        self.2 = Some(TurnAuthority {
            identity: authority,
            allow_automatic,
        });
        Ok(())
    }

    pub(super) fn client(&self, timeout: std::time::Duration) -> &reqwest::Client {
        self.1
            .get_or_init(|| crate::http_client::native_codex_websocket_client(timeout))
    }
}

fn reconnect() -> GatewayError {
    GatewayError::conflict("WebSocket identity or route changed; reconnect with full input")
        .with_code("websocket_reconnect_required")
}

pub(super) async fn send(
    client: &UpstreamClient,
    session: &NativeResponsesSocket,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
    extra: Option<&HashMap<String, String>>,
    wire: &NativeRequestWire,
) -> Result<UpstreamStreamingResponse, GatewayError> {
    let mut plan = UpstreamClient::build_request_plan(payload, req, model, true)?;
    let mut body = plan
        .body
        .take()
        .ok_or_else(|| GatewayError::bad_request("Missing WS body"))?;
    let map = body
        .as_object_mut()
        .ok_or_else(|| GatewayError::bad_request("Invalid WS body"))?;
    // Codex 0.155.1 sends stream:true even on WS; newer SDKs omit it.
    // Preserve that actual caller shape instead of enforcing documentation drift.
    if req.raw_body.get("stream").is_none() {
        map.remove("stream");
    }
    map.insert("type".into(), Value::String("response.create".into()));
    let turn = session.2.ok_or_else(reconnect)?;
    let authority = turn.identity;
    plan.method = Method::GET;
    let (builder, _) = client.native_request(payload, req, model, extra, Some(wire), &plan)?;
    let request = builder
        .try_clone()
        .ok_or_else(|| GatewayError::server_error("Cannot prepare WS handshake"))?
        .build()
        .map_err(|_| GatewayError::bad_request("Invalid WS handshake"))?;
    // Bind to target and selected credentials, not per-turn metadata. Never log
    // or expose this digest; credential changes cannot reuse an authenticated socket.
    let mut identity = Sha256::new();
    identity.update(authority);
    identity.update(request.url().as_str().len().to_le_bytes());
    identity.update(request.url().as_str());
    for name in [
        "authorization",
        "api-key",
        "x-api-key",
        "chatgpt-account-id",
        "openai-organization",
        "openai-project",
        "cookie",
        "session-id",
        "thread-id",
        "x-codex-turn-state",
        "x-codex-window-id",
        "x-codex-parent-thread-id",
    ] {
        identity.update(name);
        identity.update(request.headers().get_all(name).iter().count().to_le_bytes());
        for value in request.headers().get_all(name) {
            identity.update(value.as_bytes().len().to_le_bytes());
            identity.update(value.as_bytes());
        }
    }
    // Provider-owned headers may carry tenant/account auth beyond Bearer.
    let mut configured: Vec<_> = payload.headers.iter().collect();
    configured.sort_by(|a, b| a.0.cmp(b.0));
    for (name, value) in configured {
        identity.update(name.len().to_le_bytes());
        identity.update(name);
        identity.update(value.len().to_le_bytes());
        identity.update(value);
    }
    let binding: [u8; 32] = identity.finalize().into();
    let mut slot = session.0.clone().lock_owned().await;
    if slot
        .as_ref()
        .is_some_and(|connection| connection.binding != binding)
    {
        return Err(reconnect());
    }
    let previous = slot.as_ref().and_then(|c| c.completed.as_ref());
    if body["previous_response_id"] != req.raw_body["previous_response_id"] {
        return Err(continuation::missing());
    }
    continuation::validate(&body, previous)?;
    let enabled = turn.allow_automatic
        && transport_policy::allowed(
            &request,
            transport_policy::DELTA,
            payload.call_flow.and_then(|f| f.responses_ws_delta),
        );
    let pending = continuation::prepare(&mut body, previous, enabled);
    crate::debug_audit::plan(Some(&body));
    // A proven automatic delta is always different. Re-parsing the complete
    // client transcript here would only increase first-event latency and RSS.
    let unchanged = if pending.automatic {
        None
    } else {
        wire.unchanged_body(&body)
    };
    let text = match unchanged {
        Some(raw) => String::from_utf8(raw.to_vec())
            .map_err(|_| GatewayError::bad_request("Invalid WS UTF-8"))?,
        None => body.to_string(),
    };
    drop(body);
    let reused = slot.is_some();
    let attempt = crate::traffic::Attempt::begin("ws");
    let connection = match slot.take() {
        Some(connection) => connection,
        None => Connection {
            binding,
            authority,
            completed: None,
            socket: connect(builder, &payload.adapter, attempt.as_ref()).await?,
        },
    };
    let stream = events::stream(
        connection,
        slot,
        text,
        request.headers(),
        reused,
        attempt,
        pending,
    );
    Ok(UpstreamStreamingResponse::NativeEvents(Box::pin(stream)))
}

#[path = "native_websocket_continuation.rs"]
mod continuation;

#[path = "native_websocket_events.rs"]
mod events;

#[path = "native_websocket_handshake.rs"]
mod handshake;

#[path = "native_websocket_deflate.rs"]
mod deflate;

#[cfg(test)]
#[path = "native_websocket_transport_tests.rs"]
mod transport_tests;

fn protocol_error(message: &str) -> crate::protocol::stream_error::StreamError<rquest::Error> {
    crate::protocol::stream_error::ProtocolStreamError::invalid_data(message).into()
}

use dial::connect;

#[path = "native_websocket_dial.rs"]
mod dial;
