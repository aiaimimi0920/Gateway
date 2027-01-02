//! Pull-driven frame stream; cancellation drops an in-flight socket, never replays.
use super::*;

struct Turn {
    connection: Option<Connection>,
    slot: tokio::sync::OwnedMutexGuard<Option<Connection>>,
    request: Option<String>,
    failed: bool,
    debug: Option<crate::debug_audit::Trace>,
    envelope: Option<Value>,
    attempt: Option<crate::traffic::Attempt>,
    pending: continuation::Pending,
}

pub(super) fn stream(
    connection: Connection,
    slot: tokio::sync::OwnedMutexGuard<Option<Connection>>,
    request: String,
    headers: &axum::http::HeaderMap,
    reused: bool,
    attempt: Option<crate::traffic::Attempt>,
    pending: continuation::Pending,
) -> impl futures::Stream<
    Item = Result<bytes::Bytes, crate::protocol::stream_error::StreamError<rquest::Error>>,
> + Send {
    let debug = crate::debug_audit::current();
    let envelope = debug.as_ref().map(|t| {
        serde_json::json!({
            "method":"WS", "headers":(!reused).then(||t.headers(headers)), "reused":reused
        })
    });
    let initial = Turn {
        connection: Some(connection),
        slot,
        request: Some(request),
        failed: false,
        debug,
        envelope,
        attempt,
        pending,
    };
    futures::stream::unfold(Some(initial), |turn| async move {
        let mut turn = turn?;
        let Some(mut connection) = turn.connection.take() else {
            return turn.failed.then(|| {
                (
                    Err(protocol_error("Upstream WebSocket response failed")),
                    None,
                )
            });
        };
        // Only send after stream handoff: ambiguous writes cannot trigger fallback.
        if let Some(request) = turn.request.take() {
            let len = request.len();
            connection.socket.get_mut().attach(turn.attempt.clone());
            if let Some(a) = &turn.attempt {
                a.status(101, "identity", false);
            }
            if let (Some(t), Some(meta)) = (&turn.debug, turn.envelope.take()) {
                t.event(
                    "wire",
                    meta,
                    bytes::Bytes::copy_from_slice(request.as_bytes()),
                );
            }
            if connection
                .socket
                .send(Message::Text(request.into()))
                .await
                .is_err()
            {
                if let Some(a) = &turn.attempt {
                    a.incomplete();
                }
                if let Some(t) = &turn.debug {
                    t.issue("websocket_write_failed");
                }
                return Some((Err(protocol_error("Upstream WebSocket write failed")), None));
            }
            if let Some(a) = &turn.attempt {
                a.ws_sent(len, turn.pending.incremental, turn.pending.automatic);
            }
        }
        loop {
            match connection.socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    if let Some(a) = &turn.attempt {
                        a.ws_received(text.len());
                    }
                    if let Some(t) = &turn.debug {
                        t.data("upstream", bytes::Bytes::copy_from_slice(text.as_bytes()));
                    }
                    let event: Value = match crate::http::unambiguous_json(text.as_bytes()) {
                        Ok(event) => event,
                        Err(_) => {
                            return Some((
                                Err(protocol_error("Invalid upstream WebSocket JSON")),
                                None,
                            ))
                        }
                    };
                    if event["type"] == "response.created"
                        && !turn.pending.created(&event["response"])
                    {
                        return Some((
                            Err(protocol_error("Conflicting upstream response ID")),
                            None,
                        ));
                    }
                    let terminal = matches!(
                        event["type"].as_str(),
                        Some(
                            "response.completed"
                                | "response.failed"
                                | "response.incomplete"
                                | "response.cancelled"
                                | "error"
                        )
                    );
                    // Envelope only: taps observe usage without rewriting JSON.
                    let data = text
                        .lines()
                        .map(|line| format!("data: {line}\n"))
                        .collect::<String>()
                        + "\n";
                    if terminal {
                        connection.socket.get_mut().attach(None);
                        turn.failed = event["type"] != "response.completed"
                            || event["response"]["status"] != "completed";
                        if !turn.failed {
                            connection.completed = turn.pending.complete(&event["response"]);
                            // Legacy relays can omit the terminal ID. Preserve
                            // their successful event but do not grant any parent.
                            if connection.completed.is_none()
                                && (event["response"].get("id").is_some()
                                    || !event["response"]["error"].is_null()
                                    || !event["response"]["incomplete_details"].is_null())
                            {
                                return Some((
                                    Err(protocol_error("Invalid upstream response identity")),
                                    None,
                                ));
                            }
                            *turn.slot = Some(connection);
                        }
                    } else {
                        turn.connection = Some(connection);
                    }
                    return Some((Ok(bytes::Bytes::from(data)), Some(turn)));
                }
                Some(Ok(Message::Ping(_))) => {
                    if connection.socket.flush().await.is_err() {
                        return Some((Err(protocol_error("Upstream WebSocket pong failed")), None));
                    }
                }
                Some(Ok(Message::Pong(_))) => {}
                _ => {
                    return Some((
                        Err(protocol_error(
                            "Upstream WebSocket closed before completion",
                        )),
                        None,
                    ))
                }
            }
        }
    })
}
