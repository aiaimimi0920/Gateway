//! Explicit distributor refusals, not arbitrary model errors or generic 5xx responses.
use super::GatewayError;

pub fn is_channel_unavailable(error: &GatewayError) -> bool {
    let Some(status) = error.http_status else {
        return false;
    };
    if !matches!(status, 400 | 403 | 404 | 500 | 502 | 503) {
        return false;
    }
    let code = error.code.as_deref();
    if !matches!(
        code,
        None | Some(
            "model_not_found"
                | "upstream_stream_model_not_found"
                | "get_channel_failed"
                | "channel_not_found"
                | "model_not_available"
        )
    ) {
        return false;
    }
    let message = strip_channel_decorations(&error.message);
    if let Some(model) = message.strip_prefix("Model \"").and_then(|v| {
        v.strip_suffix("\" is not available for this group")
            .or_else(|| {
                v.strip_suffix("\" is not supported by any configured account in this group")
            })
    }) {
        return !model.trim().is_empty();
    }
    is_transient_distributor_unavailable(status, code, Some(message))
}

pub(crate) fn is_transient_distributor_unavailable(
    status: u16,
    code: Option<&str>,
    message: Option<&str>,
) -> bool {
    if !matches!(status, 400 | 404 | 500 | 502 | 503) {
        return false;
    }
    if !matches!(
        code,
        None | Some(
            "model_not_found"
                | "upstream_stream_model_not_found"
                | "get_channel_failed"
                | "channel_not_found"
                | "model_not_available"
        )
    ) {
        return false;
    }
    let Some(raw) = message else {
        return false;
    };
    let message = strip_channel_decorations(raw);
    if let Some(detail) = message.strip_prefix("当前分组 ").and_then(|v| {
        v.strip_suffix(" 无可用渠道")
            .or_else(|| v.strip_suffix(" 无可用渠道（distributor）"))
            .or_else(|| v.strip_suffix(" 无可用渠道 (distributor)"))
    }) {
        return detail
            .split_once(" 下对于模型 ")
            .or_else(|| detail.split_once(" 下模型 "))
            .is_some_and(|(group, model)| !group.trim().is_empty() && !model.trim().is_empty());
    }
    if !matches!(
        code,
        Some("model_not_found" | "upstream_stream_model_not_found" | "get_channel_failed")
    ) || !matches!(status, 404 | 500 | 502 | 503)
    {
        return false;
    }
    if let Some(detail) = message
        .strip_prefix("No available channel for model ")
        .and_then(|v| v.strip_suffix(" (distributor)"))
    {
        return detail
            .split_once(" under group ")
            .is_some_and(|(model, group)| !model.trim().is_empty() && !group.trim().is_empty());
    }
    let Some(detail) = message.strip_prefix("分组 ").and_then(|v| {
        v.strip_suffix(" 无可用渠道（distributor）")
            .or_else(|| v.strip_suffix(" 无可用渠道 (distributor)"))
            .or_else(|| v.strip_suffix(" 的可用渠道不存在（retry）"))
    }) else {
        return false;
    };
    detail
        .split_once(" 下模型 ")
        .is_some_and(|(group, model)| !group.trim().is_empty() && !model.trim().is_empty())
}

fn strip_channel_decorations(raw: &str) -> &str {
    let message = raw.trim();
    // SSE preflight prefixes its structured error code; HTTP errors do not.
    let message = message
        .strip_prefix("model_not_found: ")
        .or_else(|| message.strip_prefix("get_channel_failed: "))
        .unwrap_or(message);
    message
        .split(" (request id: ")
        .next()
        .unwrap_or(message)
        .trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::classify_upstream_error;

    #[test]
    fn only_structured_distributor_refusals_trigger_immediate_cooling() {
        for (status, code, message) in [
            (503, "model_not_found", "No available channel for model deepseek-v4.1-flash under group auto (distributor) (request id: fixture)"),
            (503, "model_not_found", "分组 default 下模型 deepseek-v4.1-flash 无可用渠道（distributor）"),
            (500, "get_channel_failed", "分组 auto 下模型 deepseek-v4.1-flash 的可用渠道不存在（retry） (request id: fixture)"),
            (400, "model_not_available", "Model \"gpt-5.4\" is not available for this group"),
            (403, "model_not_available", "Model \"gpt-5.4\" is not supported by any configured account in this group"),
            (503, "channel_not_found", "当前分组 default 下对于模型 gpt-5.4 无可用渠道 (request id: fixture)"),
        ] {
            let body = serde_json::json!({"error": {"code": code, "message": message}});
            let error = classify_upstream_error(status, &body.to_string(), None);
            assert!(is_channel_unavailable(&error));
            assert!(crate::error::is_explicit_admission_rejection(&error));
            assert!(!error.retryable);
            assert!(matches!(error.fallback_hint, crate::error::FallbackHint::FallbackProvider { .. }));
        }
        for (status, code, message) in [
            (503, "model_not_found", "model_not_found"),
            (
                503,
                "model_not_found",
                "No available channel for model m under group g",
            ),
            (
                503,
                "model_not_found",
                "No available channel for model m under group  (distributor)",
            ),
            (503, "proxy_error", "all proxies are unavailable"),
            (
                403,
                "model_not_found",
                "No available channel for model m under group g (distributor)",
            ),
            (
                503,
                "unknown",
                "No available channel for model m under group g (distributor)",
            ),
        ] {
            let body = serde_json::json!({"error": {"code": code, "message": message}});
            assert!(!is_channel_unavailable(&classify_upstream_error(
                status,
                &body.to_string(),
                None
            )));
        }
    }
}
