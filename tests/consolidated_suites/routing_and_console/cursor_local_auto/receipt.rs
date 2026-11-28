//! Fixed-vector offline smoke. This module has no process, file or network API.
//! Partial messages may duplicate the full message. Release only the final result at EOF.
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::time::{timeout_at, Instant};

pub(super) const QUESTION: &str = "Return only the value of 17 times 19.";
const SESSION: &str = "synthetic-session";
const LIMIT: usize = 16 * 1024;

fn message(role: &str, text: &str) -> Value {
    json!({"type":role,"session_id":SESSION,"message":{"role":role,"content":[{"type":"text","text":text}]}})
}

pub(super) fn vector() -> Vec<Value> {
    let mut first = message("assistant", "3");
    first["timestamp_ms"] = json!(10);
    let mut second = message("assistant", "23");
    second["timestamp_ms"] = json!(20);
    vec![
        json!({"type":"system","subtype":"init","session_id":SESSION,"model":"Auto"}),
        message("user", QUESTION),
        first,
        second,
        message("assistant", "323"),
        json!({"type":"result","subtype":"success","is_error":false,"result":"323","session_id":SESSION}),
    ]
}

pub(super) fn ndjson(events: &[Value]) -> String {
    events
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

pub(super) async fn collect(
    reader: impl AsyncRead + Unpin,
    deadline: Instant,
    exit_code: i32,
) -> Result<String, &'static str> {
    if exit_code != 0 {
        return Err("exit");
    }
    let mut buf = Vec::new();
    timeout_at(
        deadline,
        reader.take((LIMIT + 1) as u64).read_to_end(&mut buf),
    )
    .await
    .map_err(|_| "timeout")?
    .map_err(|_| "io")?;
    if buf.len() > LIMIT {
        return Err("limit");
    }
    let mut initialized = false;
    let mut user = false;
    let mut final_text = None;
    for line in std::str::from_utf8(&buf).map_err(|_| "encoding")?.lines() {
        let event: Value = serde_json::from_str(line).map_err(|_| "json")?;
        if event["session_id"] != SESSION || final_text.is_some() {
            return Err("sequence");
        }
        match event["type"].as_str() {
            Some("system")
                if !initialized
                    && event["subtype"] == "init"
                    && event["model"]
                        .as_str()
                        .is_some_and(|m| m.eq_ignore_ascii_case("auto")) =>
            {
                initialized = true
            }
            Some("user")
                if initialized
                    && !user
                    && event["message"] == message("user", QUESTION)["message"] =>
            {
                user = true
            }
            Some("assistant")
                if user
                    && event["message"]["role"] == "assistant"
                    && event["message"]["content"].as_array().is_some_and(|parts| {
                        !parts.is_empty()
                            && parts
                                .iter()
                                .all(|p| p["type"] == "text" && p["text"].is_string())
                    }) =>
            {
                ()
            }
            Some("result")
                if user
                    && event["subtype"] == "success"
                    && event["is_error"] == false
                    && event["result"] == "323" =>
            {
                final_text = event["result"].as_str().map(str::to_owned)
            }
            _ => return Err("unexpected_event"),
        }
    }
    final_text.ok_or("missing_result")
}

#[tokio::test]
async fn receipt_rejects_errors_tools_cross_session_and_truncation() {
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    let original = vector();
    let mut variants = Vec::new();
    for (idx, field, value) in [
        (0, "model", json!("paid-model")),
        (1, "session_id", json!("foreign")),
        (2, "type", json!("tool_call")),
        (5, "is_error", json!(true)),
        (5, "subtype", json!("error")),
        (5, "result", json!("wrong")),
    ] {
        let mut v = original.clone();
        v[idx][field] = value;
        variants.push(ndjson(&v));
    }
    variants.extend([
        ndjson(&original[..5]),
        ndjson(&original).repeat(2),
        "x".repeat(LIMIT + 1),
    ]);
    for wire in variants {
        assert!(collect(wire.as_bytes(), deadline, 0).await.is_err());
    }
    assert_eq!(
        collect(ndjson(&original).as_bytes(), deadline, 1).await,
        Err("exit")
    );
}

#[tokio::test]
async fn timeout_and_caller_drop_close_the_unfinished_receipt() {
    use std::time::Duration;
    use tokio::io::AsyncWriteExt;
    for cancel in [false, true] {
        let (mut peer, reader) = tokio::io::duplex(64);
        peer.write_all(b"{").await.unwrap();
        let duration = Duration::from_millis(if cancel { 5_000 } else { 25 });
        let mut read = Box::pin(collect(reader, Instant::now() + duration, 0));
        if cancel {
            assert!(futures::poll!(&mut read).is_pending());
            drop(read);
        } else {
            assert_eq!(read.await, Err("timeout"));
        }
        assert!(peer.write_all(b"x").await.is_err());
    }
}
