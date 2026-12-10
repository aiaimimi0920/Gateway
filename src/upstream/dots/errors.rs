//! ASB 在 HTTP 200 内也可能携带 RPC/turn 错误，必须保留其语义。
use super::stop;
use crate::{
    error::{classify_upstream_error, GatewayError},
    protocol::dots,
};
use serde_json::Value;

pub(super) fn rpc_error(value: &Value) -> GatewayError {
    let embedded = value
        .get("message")
        .and_then(Value::as_str)
        .and_then(|message| serde_json::from_str::<Value>(message).ok())
        .filter(Value::is_object);
    let envelope = embedded.as_ref().unwrap_or(value);
    let error = envelope
        .get("error")
        .filter(|v| v.is_object())
        .unwrap_or(envelope);
    let explicit = error
        .get("httpStatus")
        .or_else(|| error.get("status"))
        .or_else(|| envelope.get("status"))
        .and_then(Value::as_u64)
        .filter(|status| (400..600).contains(status));
    let code = error.get("code").or_else(|| envelope.get("code"));
    let status = explicit
        .map(|v| v as u16)
        .or_else(|| {
            code.and_then(Value::as_i64).and_then(|code| match code {
                3 => Some(400),
                4 => Some(504),
                5 => Some(404),
                7 => Some(403),
                8 => Some(429),
                14 => Some(503),
                16 => Some(401),
                _ => None,
            })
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
        .unwrap_or(502);
    // Unknown RPC properties may contain prompts, tokens or server request data.
    // Only the explicit error message and a bounded machine code enter diagnostics.
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .filter(|message| message.len() <= 4096)
        .unwrap_or("Dots upstream RPC failed");
    let code = error.get("code").and_then(Value::as_str).filter(|code| {
        code.len() <= 128
            && code
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte))
    });
    let diagnostic = serde_json::json!({"error":{"message":message,"code":code}});
    stop(classify_upstream_error(
        status,
        &diagnostic.to_string(),
        Some(dots::ADAPTER),
    ))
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
