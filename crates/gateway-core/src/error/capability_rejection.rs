//! Pre-inference provider/group capability and built-in tool refusals.
//!
//! When an upstream relay or group rejects a request before generation because a
//! requested built-in tool or capability (e.g. `image_generation`) is disabled for
//! that provider/group, Gateway switches to another eligible provider for the same
//! model without poisoning general text health on the rejecting provider.

use super::{ErrorKind, FallbackHint, GatewayError};

const GROUP_REFUSAL_PHRASES: &[&str] = &[
    "is not enabled for this group",
    "is not available for this group",
    "is not allowed for this group",
    "is not supported for this group",
    "is disabled for this group",
    "not enabled for current group",
    "not available for current group",
    "not supported by this channel",
    "not enabled on this channel",
];

const GROUP_CAPABILITY_SUBJECTS: &[&str] = &[
    "image generation",
    "image_generation",
    "image tool",
    "image",
    "web search",
    "web_search",
    "code interpreter",
    "code_interpreter",
    "file search",
    "file_search",
    "computer use",
    "computer_use",
    "mcp",
    "function calling",
    "tool",
    "tools",
    "vision",
    "audio",
    "multimodal",
];

const ZH_GROUP_PREFIXES: &[&str] = &[
    "当前分组不支持",
    "该分组不支持",
    "本分组不支持",
    "当前分组未开启",
    "该分组未开启",
    "当前分组未启用",
    "该分组未启用",
    "当前渠道不支持",
    "该渠道不支持",
];

const ZH_CAPABILITY_SUBJECTS: &[&str] = &[
    "图片",
    "图像",
    "画图",
    "绘图",
    "生图",
    "工具",
    "联网",
    "搜索",
    "代码解释器",
    "文件搜索",
    "函数调用",
    "视觉",
    "语音",
    "image_generation",
    "image generation",
    "tool",
];

const DIRECT_TOOL_UNSUPPORTED_PHRASES: &[&str] = &[
    "unknown variant `image_generation`",
    "unknown variant `code_interpreter`",
    "unknown variant `file_search`",
    "unknown variant `computer_use",
    "unknown variant `mcp`",
    "image generation is not supported",
    "image_generation is not supported",
    "image tool is not supported",
    "does not support image generation",
    "does not support image_generation",
    "does not support image tool",
    "hosted tool 'image_generation' is not supported",
    "hosted tool \"image_generation\" is not supported",
    "built-in tool 'image_generation' is not supported",
    "built-in tool \"image_generation\" is not supported",
    "tool type 'image_generation' is not supported",
    "tool type \"image_generation\" is not supported",
    "tool 'image_generation' is not supported",
    "tool \"image_generation\" is not supported",
    "unsupported tool type: image_generation",
    "unsupported tool: image_generation",
];

pub fn is_provider_capability_rejection(status: u16, code: Option<&str>, message: &str) -> bool {
    if !matches!(status, 400 | 403 | 422 | 501 | 502) {
        return false;
    }
    // `web_search_compat` owns HTTP 400 optional-search learning and stripping.
    if matches!(code.map(str::trim), Some("unsupported_web_search")) {
        return false;
    }
    let trimmed = message.trim();
    if trimmed.is_empty() || trimmed.len() > 1024 {
        return false;
    }
    let lower = trimmed.to_lowercase();
    if status == 400
        && (lower == "unsupported_web_search" || lower.contains("unknown variant `web_search`"))
    {
        return false;
    }
    // Never reinterpret safety/moderation, context-window, auth, or malformed JSON errors.
    if [
        "content filter",
        "content_filter",
        "content policy",
        "safety",
        "moderat",
        "policy violation",
        "context length",
        "maximum context",
        "token limit",
        "tokens exceed",
        "token exceed",
        "invalid api key",
        "invalid_api_key",
        "unauthorized",
        "token_invalidated",
        "token_revoked",
        "deactivated_workspace",
        "appidnoautherror",
        "invalid json",
        "malformed json",
        "syntax error",
    ]
    .iter()
    .any(|blocked| lower.contains(blocked))
    {
        return false;
    }

    if matches!(status, 400 | 403 | 502) {
        let group_disabled = GROUP_REFUSAL_PHRASES.iter().any(|p| lower.contains(p))
            && GROUP_CAPABILITY_SUBJECTS.iter().any(|s| lower.contains(s));
        let zh_group_disabled = ZH_GROUP_PREFIXES.iter().any(|p| trimmed.contains(p))
            && ZH_CAPABILITY_SUBJECTS
                .iter()
                .any(|s| trimmed.contains(s) || lower.contains(s));
        if group_disabled || zh_group_disabled {
            return true;
        }
    }

    if DIRECT_TOOL_UNSUPPORTED_PHRASES
        .iter()
        .any(|p| lower.contains(p))
    {
        return true;
    }

    (lower.contains("hosted tool")
        || lower.contains("built-in tool")
        || lower.contains("tool type"))
        && lower.contains("not supported")
        && [
            "image",
            "code_interpreter",
            "file_search",
            "computer_use",
            "mcp",
        ]
        .iter()
        .any(|cap| lower.contains(cap))
}

pub(super) fn classify(
    status: u16,
    code: Option<&str>,
    message: &str,
    provider: Option<&str>,
) -> Option<GatewayError> {
    if !is_provider_capability_rejection(status, code, message) {
        return None;
    }
    let kind =
        super::classification::kind_from_http_status(status).unwrap_or(ErrorKind::BadRequest);
    Some(GatewayError {
        kind,
        message: super::sanitize_provider_error_message(message),
        code: Some("provider_capability_unsupported".into()),
        http_status: Some(status),
        // Retrying the same candidate with the same tool payload cannot succeed.
        retryable: false,
        fallback_hint: FallbackHint::FallbackProvider {
            reason: "Provider or group does not support a requested tool or capability; try another eligible provider.".into(),
        },
        provider_name: provider.map(str::to_owned),
        upstream_retry_after_ms: None,
        native_transport: None,
        luma_generation_failure: None,
    })
}

pub fn is_provider_capability_unsupported(error: &GatewayError) -> bool {
    // Self-reported upstream codes alone cannot grant non-idempotent replay slots.
    !error.retryable
        && error.code.as_deref() == Some("provider_capability_unsupported")
        && error.should_fallback()
        && error
            .http_status
            .is_some_and(|status| is_provider_capability_rejection(status, None, &error.message))
}

#[cfg(test)]
mod tests {
    use super::super::{classify_upstream_error, is_explicit_admission_rejection};
    use super::*;

    const MIXED_JSON_AND_SSE_403: &str = concat!(
        r#"{"error":{"message":"Image generation is not enabled for this group","type":"permission_error"}}"#,
        "event: response.failed\ndata: {\"type\":\"response.failed\",\"sequence_number\":0,\"response\":{\"id\":\"resp_52b3a2\",\"error\":{\"message\":\"Image generation is not enabled for this group\",\"code\":\"permission_error\"}}}\n\n"
    );

    #[test]
    fn mixed_json_and_sse_group_image_tool_403_triggers_provider_fallback_and_admission_allowance()
    {
        let error = classify_upstream_error(403, MIXED_JSON_AND_SSE_403, Some("custom-api-2"));
        assert_eq!(
            error.message,
            "Image generation is not enabled for this group"
        );
        assert_eq!(
            error.code.as_deref(),
            Some("provider_capability_unsupported")
        );
        assert_eq!(error.http_status, Some(403));
        assert!(!error.retryable);
        assert!(error.should_fallback());
        assert!(is_provider_capability_unsupported(&error));
        assert!(is_explicit_admission_rejection(&error));
    }

    #[test]
    fn hosted_image_tool_400_and_zh_group_refusal_classify_as_capability_fallback() {
        for (status, body) in [
            (
                400,
                r#"{"error":{"message":"Hosted tool 'image_generation' is not supported on this provider","type":"invalid_request_error"}}"#,
            ),
            (
                400,
                r#"{"error":{"message":"Failed to deserialize the JSON body into the target type: tools[0].type: unknown variant `image_generation`, expected `function`"}}"#,
            ),
            (
                403,
                r#"{"error":{"message":"当前分组不支持图片生成工具","type":"permission_error"}}"#,
            ),
        ] {
            let error = classify_upstream_error(status, body, Some("fixture"));
            assert!(is_provider_capability_unsupported(&error), "{error:?}");
            assert!(is_explicit_admission_rejection(&error), "{error:?}");
        }
    }

    #[test]
    fn spoofed_code_policy_denial_auth_and_web_search_400_stay_excluded() {
        for (status, body) in [
            (
                403,
                r#"{"error":{"code":"provider_capability_unsupported","message":"unrelated provider failure"}}"#,
            ),
            (
                403,
                r#"{"error":{"message":"Image generation blocked by safety content policy"}}"#,
            ),
            (401, r#"{"error":{"message":"Invalid API key"}}"#),
            (
                400,
                r#"{"error":{"code":"unsupported_web_search","message":"Unsupported tool"}}"#,
            ),
            (
                400,
                r#"{"error":{"message":"Failed to deserialize the JSON body into the target type: tools[0].type: unknown variant `web_search`, expected `function`"}}"#,
            ),
        ] {
            let error = classify_upstream_error(status, body, None);
            assert!(!is_provider_capability_unsupported(&error), "{error:?}");
        }
    }
}
