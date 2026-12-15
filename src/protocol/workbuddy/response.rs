//! Both modes consume the same bounded Chat SSE guard. Never release a successful
//! terminal frame for a partial tool call or turn a broken stream into a retry.
use crate::{
    error::{FallbackHint, GatewayError},
    protocol::{
        canonical::CanonicalRelayResponse,
        openai,
        stream_error::{ProtocolStreamError, StreamError},
    },
    upstream::response_types::NativeEventStream,
};
use bytes::Bytes;
use futures::{Stream, StreamExt, TryStreamExt};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn failure() -> GatewayError {
    let mut e = GatewayError::server_error("WorkBuddy did not return a complete Chat stream.")
        .with_code("workbuddy_invalid_stream");
    e.http_status = Some(502);
    e.retryable = false;
    e.fallback_hint = FallbackHint::Abort {
        reason: "Do not replay WorkBuddy inference.".into(),
    };
    e
}
fn malformed() -> ProtocolStreamError {
    ProtocolStreamError::classified("Invalid WorkBuddy Chat stream", failure())
}
pub(super) fn guard(
    stream: impl Stream<Item = Result<Bytes, rquest::Error>> + Send + 'static,
) -> NativeEventStream {
    Box::pin(openai::chat_stream::require_completion(
        stream.map_err(StreamError::Transport),
        malformed,
    ))
}

#[derive(Default)]
struct Call {
    id: String,
    name: String,
    arguments: String,
}
#[derive(Default)]
struct Reply {
    size: usize,
    content: bool,
    text: String,
    calls: BTreeMap<u64, Call>,
    finish: Option<String>,
    usage: Option<Value>,
    model: Option<String>,
}
impl Reply {
    // The shared guard emits exactly one normalized data frame per item, with
    // finish, usage and DONE separated from live deltas.
    fn observe(&mut self, frame: &Bytes, buffered: bool) -> Result<(), ProtocolStreamError> {
        self.size = self
            .size
            .checked_add(frame.len())
            .filter(|n| *n <= 32 * 1024 * 1024)
            .ok_or_else(malformed)?;
        if frame.as_ref() == b"data: [DONE]\n\n" {
            return Ok(());
        }
        let data = frame.strip_prefix(b"data: ").ok_or_else(malformed)?;
        let mut v: Value = serde_json::from_slice(data).map_err(|_| malformed())?;
        if let Some(model) = v["model"].as_str().filter(|m| !m.is_empty()) {
            if self.model.as_deref().is_some_and(|m| m != model) {
                return Err(malformed());
            }
            if self.model.is_none() {
                self.model = Some(model.into());
            }
        }
        if !v["usage"].is_null() {
            self.usage = Some(v["usage"].take());
        }
        let choices = v["choices"].as_array().ok_or_else(malformed)?;
        let Some(c) = choices.first() else {
            return Ok(());
        };
        if choices.len() != 1 || c["index"] != 0 {
            return Err(malformed());
        }
        let d = &c["delta"];
        if !d["function_call"].is_null() {
            return Err(malformed());
        }
        if let Some(text) = d["content"].as_str() {
            self.content |= !text.is_empty();
            if buffered {
                self.text.push_str(text);
            }
        }
        for delta in d["tool_calls"].as_array().into_iter().flatten() {
            if self.finish.is_some() {
                return Err(malformed());
            }
            let index = delta["index"].as_u64().ok_or_else(malformed)?;
            let call = self.calls.entry(index).or_default();
            for (field, part) in [
                (&mut call.id, &delta["id"]),
                (&mut call.name, &delta["function"]["name"]),
                (&mut call.arguments, &delta["function"]["arguments"]),
            ] {
                if let Some(s) = part.as_str() {
                    field.push_str(s);
                }
            }
        }
        if let Some(reason) = c["finish_reason"].as_str() {
            if self.finish.is_some()
                || (reason == "stop" && !self.content && self.calls.is_empty())
                || reason == "function_call"
                || (!self.calls.is_empty() && reason != "tool_calls")
                || self.calls.values().any(|call| {
                    call.id.is_empty()
                        || call.name.is_empty()
                        || !crate::protocol::unique_json::parse(call.arguments.as_bytes())
                            .is_ok_and(|v| v.is_object())
                })
            {
                return Err(malformed());
            }
            self.finish = Some(reason.into());
        }
        Ok(())
    }
}
pub(super) fn live(stream: NativeEventStream) -> NativeEventStream {
    Box::pin(futures::stream::try_unfold(
        (stream, Reply::default()),
        |(mut stream, mut reply)| async move {
            let Some(frame) = stream.try_next().await? else {
                return Ok(None);
            };
            reply.observe(&frame, false)?;
            Ok(Some((frame, (stream, reply))))
        },
    ))
}
pub(super) async fn collect(
    mut stream: NativeEventStream,
    model: &str,
) -> Result<CanonicalRelayResponse, GatewayError> {
    let mut reply = Reply::default();
    while let Some(frame) = stream.next().await {
        reply
            .observe(&frame.map_err(|_| failure())?, true)
            .map_err(|_| failure())?;
    }
    let mut message = json!({"role":"assistant","content":reply.text});
    if !reply.calls.is_empty() {
        message["tool_calls"] = reply
            .calls
            .into_values()
            .map(|c| {
                json!({
                    "type":"function","id":c.id,"function":{"name":c.name,"arguments":c.arguments}
                })
            })
            .collect();
    }
    let mut body = json!({"model":reply.model.as_deref().unwrap_or(model),
        "choices":[{"index":0,"message":message,"finish_reason":reply.finish}]});
    if let Some(usage) = reply.usage {
        body["usage"] = usage;
    }
    openai::chat_admission::validate(&body).map_err(|_| failure())?;
    openai::unpack_native_chat_response(&body).map_err(|_| failure())
}
