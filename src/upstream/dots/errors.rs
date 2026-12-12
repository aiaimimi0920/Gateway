//! ASB 在 HTTP 200 内也可能携带 RPC/turn 错误，必须保留其语义。
use super::stop;
use crate::{
    error::{classify_upstream_error, ErrorKind, GatewayError},
    protocol::dots,
};
use serde_json::Value;

pub(super) fn timeout(message: &'static str) -> GatewayError {
    let mut error = GatewayError::server_error(message).with_code("dots_timeout");
    error.kind = ErrorKind::Timeout;
    error.http_status = Some(504);
    stop(error)
}

/// Unary receipts and Attach frames share the same outer RPC status contract.
/// Do not scan nested event payloads or tool arguments for application codes.
pub(super) fn check_envelope(value: &Value) -> Result<(), GatewayError> {
    for envelope in [Some(value), value.get("result")].into_iter().flatten() {
        if envelope.get("error").is_some_and(|error| !error.is_null())
            || envelope
                .get("code")
                .is_some_and(|code| !code.is_null() && code != 0 && code != "OK")
        {
            return Err(rpc_error(envelope));
        }
    }
    Ok(())
}

pub(super) fn rpc_error(value: &Value) -> GatewayError {
    let outer = error_object(value);
    let embedded = [outer, value].into_iter().find_map(|value| {
        value
            .get("message")
            .and_then(Value::as_str)
            .and_then(|message| serde_json::from_str::<Value>(message).ok())
            .filter(Value::is_object)
    });
    let envelope = embedded.as_ref().unwrap_or(outer);
    let error = error_object(envelope);
    // A JSON-encoded message may add details without repeating the RPC status.
    // Unknown/null fields do not mask recognized outer error metadata.
    let layers = [error, envelope, outer, value];
    let status = layers
        .into_iter()
        .find_map(explicit_status)
        .or_else(|| layers.into_iter().find_map(error_status))
        .unwrap_or(502);
    // Unknown RPC properties may contain prompts, tokens or server request data.
    // Only the explicit error message and a bounded machine code enter diagnostics.
    let message = [error, outer]
        .into_iter()
        .filter_map(|value| value.get("message").and_then(Value::as_str))
        .filter(|message| message.len() <= 4096)
        // Never echo the JSON carrier, which may contain unrelated private fields.
        .find(|message| {
            !serde_json::from_str::<Value>(message).is_ok_and(|value| value.is_object())
        })
        .unwrap_or("Dots upstream RPC failed");
    let code = layers.into_iter().find_map(|value| {
        value.get("code").and_then(Value::as_str).filter(|code| {
            code.len() <= 128
                && code
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte))
        })
    });
    let diagnostic = serde_json::json!({"error":{"message":message,"code":code}});
    stop(classify_upstream_error(
        status,
        &diagnostic.to_string(),
        Some(dots::ADAPTER),
    ))
}

fn error_object(value: &Value) -> &Value {
    value
        .get("error")
        .filter(|v| v.is_object())
        .unwrap_or(value)
}

fn explicit_status(error: &Value) -> Option<u16> {
    [error.get("httpStatus"), error.get("status")]
        .into_iter()
        .flatten()
        .find_map(|value| value.as_u64().filter(|status| (400..600).contains(status)))
        .map(|status| status as u16)
}

fn error_status(error: &Value) -> Option<u16> {
    let code = error.get("code");
    code.and_then(Value::as_i64)
        .and_then(|code| match code {
            3 => Some(400),
            4 => Some(504),
            5 => Some(404),
            7 => Some(403),
            8 => Some(429),
            14 => Some(503),
            16 => Some(401),
            _ => None,
        })
        .or_else(|| code.and_then(Value::as_str).and_then(status_for))
        .or_else(|| {
            error
                .get("type")
                .and_then(Value::as_str)
                .and_then(status_for)
        })
        .or_else(|| {
            error.get("codexErrorInfo").and_then(|info| {
                info.as_str()
                    .or_else(|| info.get("string").and_then(Value::as_str))
                    .and_then(status_for)
                    .or_else(|| info.as_object()?.keys().find_map(|key| status_for(key)))
            })
        })
}

fn status_for(code: &str) -> Option<u16> {
    let normalized = code.to_ascii_lowercase().replace('_', "");
    let normalized = normalized
        .strip_prefix("codexerrorinfostring")
        .unwrap_or(&normalized);
    Some(match normalized {
        "invalidargument"
        | "invalidrequesterror"
        | "badrequest"
        | "invalidjsonschema"
        | "contextwindowexceeded"
        | "contextlengthexceeded" => 400,
        "unauthenticated" | "authenticationerror" | "invalidapikey" | "tokenrevoked" => 401,
        "permissiondenied" | "permissionerror" => 403,
        "notfound" | "notfounderror" | "modelnotfound" => 404,
        "resourceexhausted" | "ratelimiterror" | "ratelimitexceeded" | "usagelimitexceeded" => 429,
        "unavailable"
        | "serveroverloaded"
        | "overloadederror"
        | "policycapacityunavailable"
        | "flexunavailable" => 503,
        "deadlineexceeded" => 504,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dots_explicit_status_precedes_mapped_codes_and_keeps_plain_message() {
        let error = rpc_error(&json!({
            "message":r#"{"status":403,"error":{"code":8,"message":"fixture explicit"}}"#
        }));
        assert_eq!(error.http_status, Some(403));
        assert!(error.message.contains("fixture explicit"));
        let error = rpc_error(&json!({
            "message":r#"{"code":8,"private":"fixture_private_carrier"}"#,
            "error":{"message":"fixture backoff"}
        }));
        assert_eq!(error.http_status, Some(429));
        assert!(error.message.contains("fixture backoff"));
        assert!(!error.message.contains("fixture_private_carrier"));
    }

    #[test]
    fn dots_nested_rpc_message_preserves_outer_status_and_skips_invalid_status_fields() {
        for value in [
            json!({"code":8,"message":r#"{"error":{"message":"fixture backoff"}}"#}),
            json!({"code":"RESOURCE_EXHAUSTED","message":r#"{"error":{"message":"fixture backoff"}}"#}),
            json!({"httpStatus":null,"status":429,"message":"fixture backoff"}),
            json!({"httpStatus":"invalid","status":429,"message":"fixture backoff"}),
            json!({"error":{"httpStatus":200,"status":429,"message":"fixture backoff"}}),
            json!({"message":r#"{"code":8,"error":{"code":null}}"#}),
            json!({"message":r#"{"code":8,"error":{"code":"UNKNOWN"}}"#}),
            json!({"message":r#"{"httpStatus":429,"error":{"httpStatus":null}}"#}),
            json!({"code":8,"error":{"code":null,"message":"fixture backoff"}}),
            json!({"error":{"message":r#"{"error":{"code":"RESOURCE_EXHAUSTED","message":"fixture backoff"}}"#}}),
        ] {
            let error = rpc_error(&value);
            assert_eq!(error.http_status, Some(429), "{value}");
            assert!(!error.retryable);
            assert!(matches!(
                error.fallback_hint,
                crate::error::FallbackHint::Abort { .. }
            ));
        }
    }

    #[test]
    fn dots_inner_errors_retain_status_without_enabling_retry() {
        for (body, status) in [
            (json!({"code":16,"message":"fixture auth"}), 401),
            (
                json!({"code":"RESOURCE_EXHAUSTED","message":"fixture limit"}),
                429,
            ),
            (
                json!({"codexErrorInfo":{"usageLimitExceeded":{}},"message":"fixture quota"}),
                429,
            ),
            (
                json!({"message":json!({"error":{"type":"invalid_request_error","code":"invalid_json_schema","message":"bad schema"}}).to_string()}),
                400,
            ),
        ] {
            let error = rpc_error(&body);
            assert_eq!(error.http_status, Some(status));
            assert!(!error.retryable);
            assert!(matches!(
                error.fallback_hint,
                crate::error::FallbackHint::Abort { .. }
            ));
        }
    }

    #[test]
    fn dots_unknown_error_properties_are_not_exposed_in_diagnostics() {
        let error = rpc_error(&json!({
            "code":"RESOURCE_EXHAUSTED",
            "message":"fixture quota exhausted",
            "request":{"prompt":"private prompt","authorization":"private token"},
            "stack":"private stack",
            "details":{"account":"private account"}
        }));
        assert!(error.message.contains("fixture quota exhausted"));
        for secret in [
            "private prompt",
            "private token",
            "private stack",
            "private account",
        ] {
            assert!(!error.message.contains(secret));
        }
        assert_eq!(error.http_status, Some(429));
    }
}
