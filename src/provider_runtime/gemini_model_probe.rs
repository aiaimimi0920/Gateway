//! Exact-account Gemini prompt proof via the production accumulator, without routing fallback.
use super::{
    console_model_probe::ModelProbeResult, ProviderPayloadProbeReport, ProviderPayloadProbeStatus,
};
use crate::{
    db::provider_credential_model_states::recovery::ModelHealthRecovery,
    error::GatewayError,
    protocol::aistudio_web,
    protocol::gemini::{
        shared::{is_browser_challenge, GEMINI_CANVAS_WEB_REVERSE_MODULAR_ADAPTER},
        web_reverse::GEMINI_WEB_SESSION_INVALID_CODE,
    },
    protocol::gemini_canvas::{CANVAS_HTTP_SESSION_INVALID_CODE, GEMINI_CANVAS_HTTP_TEXT_MODELS},
    routing::config::CredentialProbeTarget,
    state::AppState,
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[cfg(test)]
#[path = "aistudio_model_probe_tests.rs"]
mod aistudio_tests;

pub(super) async fn probe(
    state: &AppState,
    target: &CredentialProbeTarget,
    model: &str,
    prompt: &str,
) -> (String, ProviderPayloadProbeReport) {
    let studio = target.payload.adapter == aistudio_web::AISTUDIO_WEB_REVERSE_ADAPTER;
    let surface = if studio {
        // Check the resolved model, not an operator-supplied alias. A fixture
        // response must never prove account health, even with a valid model.
        if model != aistudio_web::AISTUDIO_TEXT_MODEL
            || !matches!(aistudio_web::config_from_payload(&target.payload), Ok(config) if !config.fixture_transport)
        {
            return (
                "AI Studio Web text test".into(),
                ProviderPayloadProbeReport {
                    status: ProviderPayloadProbeStatus::Unsupported,
                    message: "AI Studio Web requires a supported text model and a real account. No request was sent.".into(),
                    health_recovery: None,
                    answer: None,
                },
            );
        }
        "AI Studio Web"
    } else if crate::protocol::vertex_express::owns_payload(&target.payload) {
        "Vertex Express"
    } else if target.payload.canonical_adapter() == GEMINI_CANVAS_WEB_REVERSE_MODULAR_ADAPTER {
        // Check the resolved model, including aliases, before counting a call or touching health.
        if !GEMINI_CANVAS_HTTP_TEXT_MODELS.contains(&model) {
            return (
                "Gemini Canvas text test".into(),
                ProviderPayloadProbeReport {
                    status: ProviderPayloadProbeStatus::Unsupported,
                    message: "Select a supported Gemini Canvas text model. No request was sent."
                        .into(),
                    health_recovery: None,
                    answer: None,
                },
            );
        }
        "Gemini Canvas"
    } else if target.payload.canonical_adapter() == "gemini_web_compatible" {
        "Gemini Web"
    } else {
        "Gemini API"
    };
    let point = format!("{surface} model call (model: {model})");
    let audit = super::model_probe_recording::begin(state, target, model, false).await;
    let started = Instant::now();
    // The Studio HTTP worker has a bounded, potentially longer, generation deadline.
    let seconds = if studio { 180 } else { 60 };
    let outcome = tokio::time::timeout(
        Duration::from_secs(seconds),
        generate(state, target, model, prompt),
    )
    .await;
    let (result, skip_health_update) = match outcome {
        Ok(Ok(result)) => (result, false),
        Ok(Err(error)) if studio => studio_error(error),
        Ok(Err(error)) => project_error(error),
        Err(_) => (
            failed(
                None,
                &format!("Model call timed out after {seconds} seconds."),
            ),
            false,
        ),
    };
    let health_recovery = if skip_health_update {
        // Deployment errors and network checkpoints cannot establish account health.
        super::model_probe_recording::finish_without_health(
            target,
            model,
            audit,
            started.elapsed(),
            &result,
        )
        .await;
        ModelHealthRecovery::FailureNotPenalized
    } else {
        super::model_probe_recording::finish(
            state,
            target,
            model,
            audit,
            started.elapsed(),
            &result,
        )
        .await
    };
    let answer = result.reply.as_ref().ok().cloned();
    let (status, message) = match result.reply {
        Ok(reply) => (
            ProviderPayloadProbeStatus::Passed,
            format!(
                "Model call passed. Model: {model}. Reply: {}",
                reply.chars().take(320).collect::<String>()
            ),
        ),
        Err(error) => (
            ProviderPayloadProbeStatus::Failed,
            format!("Model call failed. Model: {model}. {error}"),
        ),
    };
    (
        point,
        ProviderPayloadProbeReport {
            health_recovery: Some(health_recovery),
            status,
            message,
            answer,
        },
    )
}

async fn generate(
    state: &AppState,
    target: &CredentialProbeTarget,
    model: &str,
    prompt: &str,
) -> Result<ModelProbeResult, GatewayError> {
    let request = crate::protocol::openai::normalize_chat_completions(json!({
        "model": model, "stream": false, "max_tokens": 256,
        "messages": [{"role": "user", "content": prompt}]
    }));
    let Ok(request) = request else {
        return Ok(failed(None, "Cannot build the Gemini model test request."));
    };
    // The production dispatcher uses only this payload, without account fallback.
    let response = state
        .upstream_client
        .execute(&target.payload, &request, model, None)
        .await?;
    if response.text.trim().is_empty() || response.finish_reason.as_deref() != Some("stop") {
        return Ok(failed(
            Some(200),
            "No completed non-empty assistant reply was returned.",
        ));
    }
    // Express's single text proof is not a tool execution or a truncated answer.
    // Preserve the existing Gemini/Web probe contract outside this product.
    if crate::protocol::vertex_express::owns_payload(&target.payload)
        && (!response.tool_calls.is_empty() || response.text.chars().count() > 8192)
    {
        return Ok(failed(
            Some(200),
            "Vertex Express test requires a completed text-only reply of at most 8192 characters.",
        ));
    }
    let usage = response.usage.map_or(Value::Null, |usage| json!({
        "prompt_tokens":usage.prompt_tokens,"completion_tokens":usage.completion_tokens,"total_tokens":usage.total_tokens
    }));
    let mut reply = response.text;
    for secret in std::iter::once(target.payload.api_key.as_str())
        .chain(target.payload.auth_token.as_deref())
        .chain(target.payload.headers.values().map(String::as_str))
        .filter(|value| !value.is_empty())
    {
        reply = reply.replace(secret, "[redacted]");
    }
    // Web bootstrap/session material is not an API Key, but must not enter probe evidence.
    for field in ["accessToken", "sessionId", "requestContextHeader"] {
        if let Some(secret) = target
            .payload
            .extra_body
            .as_ref()
            .and_then(|extra| extra.get(field))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
        {
            reply = reply.replace(secret, "[redacted]");
        }
    }
    Ok(ModelProbeResult {
        status: Some(200),
        usage,
        reply: Ok(crate::error::sanitize_provider_error_message(&reply)
            .chars()
            .take(8192)
            .collect()),
    })
}

fn studio_error(error: GatewayError) -> (ModelProbeResult, bool) {
    let code = error.code.as_deref().unwrap_or_default();
    if let Some(message) = aistudio_web::deployment_error_message(code) {
        return (failed(None, &format!("{message} ({code})")), true);
    }
    // Never echo worker text, credentials, or an arbitrary upstream error code.
    let message = match code {
        "aistudio_http_login_required" => "Sign in again and reimport this account.",
        "aistudio_http_cookie_import_required"
        | "aistudio_http_cookie_material_invalid"
        | "aistudio_http_signing_cookie_missing" => "Reimport the account's web session.",
        "aistudio_http_state_unavailable" | "aistudio_http_capacity_unavailable" => {
            return (
                failed(
                    error.http_status,
                    &format!("AI Studio Web: The local runtime state or proof capacity was temporarily unavailable. ({code})"),
                ),
                true,
            )
        }
        "aistudio_http_permission_denied" => "The request was denied. Check account permissions.",
        "aistudio_http_model_unavailable" => "The model is unavailable for this account.",
        "aistudio_http_deadline_exceeded" => "The request timed out.",
        _ => {
            return (
                failed(
                    error.http_status,
                    "AI Studio Web request failed. Private details were omitted.",
                ),
                false,
            )
        }
    };
    (
        failed(
            error.http_status,
            &format!("AI Studio Web: {message} ({code})"),
        ),
        false,
    )
}

fn project_error(error: GatewayError) -> (ModelProbeResult, bool) {
    let status = error
        .http_status
        .map_or_else(|| "unknown".into(), |status| status.to_string());
    if let Some(code) = error
        .code
        .as_deref()
        .filter(|code| is_browser_challenge(Some(code)))
    {
        return (
            failed(error.http_status, &format!(
                "{code} (HTTP {status}): Google requires browser verification. Check Gemini in your browser before retrying; the account was not marked unhealthy."
            )),
            true,
        );
    }
    if let Some(code @ (GEMINI_WEB_SESSION_INVALID_CODE | CANVAS_HTTP_SESSION_INVALID_CODE)) =
        error.code.as_deref()
    {
        return (
            failed(
                error.http_status,
                &format!(
                    "{code} (HTTP {status}): Google requires a fresh sign-in for this session."
                ),
            ),
            false,
        );
    }
    (
        failed(
            error.http_status,
            &format!(
                "Gemini model request failed ({:?}, HTTP {status}).",
                error.kind
            ),
        ),
        false,
    )
}

fn failed(status: Option<u16>, message: &str) -> ModelProbeResult {
    ModelProbeResult {
        status,
        reply: Err(message.into()),
        usage: Value::Null,
    }
}
