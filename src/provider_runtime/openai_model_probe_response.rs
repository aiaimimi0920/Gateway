//! Legacy generic OpenAI console response handling; product probes own stricter wire contracts.
use super::console_model_probe::ModelProbeResult;
use crate::{routing::config::CredentialProbeTarget, state::AppState};
use futures::StreamExt;
use serde_json::Value;
use std::time::Duration;

pub(super) async fn workbuddy(
    state: &AppState,
    target: &CredentialProbeTarget,
    model: &str,
    prompt: &str,
    region: crate::protocol::workbuddy::Region,
) -> ModelProbeResult {
    if state
        .route_config
        .snapshot()
        .model_probe_identity(target, model)
        .is_none()
    {
        return failed(None, "WorkBuddy credential binding changed; call not sent.");
    }
    let Ok(request) = crate::protocol::openai::normalize_chat_completions(serde_json::json!({
        "model":model,"messages":[{"role":"user","content":prompt}],"max_tokens":256
    })) else {
        return failed(None, "Invalid WorkBuddy test request.");
    };
    let result = crate::protocol::workbuddy::execute(
        &state.upstream_client,
        region,
        &target.payload,
        &request,
        model,
    )
    .await;
    let reply = match result {
        Ok(r) => r,
        Err(e) => {
            return failed(
                e.http_status,
                "WorkBuddy model test failed; check session and model availability.",
            )
        }
    };
    if reply.text.trim().is_empty()
        || !reply.tool_calls.is_empty()
        || reply.finish_reason.as_deref() != Some("stop")
    {
        return failed(Some(200), "WorkBuddy did not return a complete text reply.");
    }
    let text =
        crate::protocol::workbuddy::safe_preview(region, &target.payload.api_key, &reply.text);
    ModelProbeResult {
        status: Some(200),
        usage: reply.usage.map_or(Value::Null, |u| {
            serde_json::json!({
                "prompt_tokens":u.prompt_tokens,"completion_tokens":u.completion_tokens,
                "total_tokens":u.total_tokens,"cache_read_input_tokens":u.cache_read_input_tokens
            })
        }),
        reply: Ok(text),
    }
}

pub(super) async fn generate(
    state: &AppState,
    target: &CredentialProbeTarget,
    plan: &crate::upstream::common::RequestPlan,
) -> ModelProbeResult {
    let request = crate::upstream::common::build_request_builder_from_plan(
        state.upstream_client.client(),
        Duration::from_secs(60),
        plan,
        crate::upstream::headers::build_upstream_headers(&target.payload),
    );
    let response = match request.send().await {
        Ok(response) => response,
        Err(error) if error.is_timeout() => {
            return failed(None, "Model call timed out after 60 seconds.")
        }
        Err(_) => return failed(None, "Cannot reach the configured model endpoint."),
    };
    let status = response.status().as_u16();
    if !response.status().is_success() {
        let reason = match status {
            401 => "Credential authentication rejected",
            403 => "Credential has no access to this model",
            404 => "Configured model or generation endpoint was not found",
            429 => "Upstream rate limit or quota exhausted",
            _ => "Upstream model request failed",
        };
        return failed(Some(status), &format!("HTTP {status}: {reason}."));
    }
    // Bound the complete response, not just the preview; never log upstream bodies or keys.
    let stream = response.bytes_stream();
    futures::pin_mut!(stream);
    let mut bytes = Vec::new();
    loop {
        match stream.next().await {
            Some(Ok(chunk)) if bytes.len() + chunk.len() <= 65_536 => {
                bytes.extend_from_slice(&chunk)
            }
            Some(Ok(_)) => return failed(Some(status), "Model response exceeded 64 KiB."),
            None => break,
            Some(Err(_)) => return failed(Some(status), "Model response was interrupted."),
        }
    }
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return failed(Some(status), "Model endpoint returned invalid JSON.");
    };
    let content = body
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::trim);
    if body.get("error").is_some_and(|value| !value.is_null()) || content.is_none_or(str::is_empty)
    {
        return failed(
            Some(status),
            "HTTP succeeded but no non-empty assistant reply was returned.",
        );
    }
    if body
        .pointer("/choices/0/finish_reason")
        .and_then(Value::as_str)
        == Some("length")
    {
        return failed(
            Some(status),
            "Model hit the test token limit before completing its reply.",
        );
    }
    let mut reply = content.unwrap_or_default().to_string();
    for secret in std::iter::once(target.payload.api_key.as_str())
        .chain(target.payload.auth_token.as_deref())
        .chain(target.payload.headers.values().map(String::as_str))
        .filter(|value| !value.is_empty())
    {
        reply = reply.replace(secret, "[redacted]");
    }
    let reply = crate::error::sanitize_provider_error_message(&reply)
        .chars()
        .take(8192)
        .collect();
    ModelProbeResult {
        status: Some(status),
        reply: Ok(reply),
        usage: body.get("usage").cloned().unwrap_or(Value::Null),
    }
}

fn failed(status: Option<u16>, message: &str) -> ModelProbeResult {
    ModelProbeResult {
        status,
        reply: Err(message.into()),
        usage: Value::Null,
    }
}
