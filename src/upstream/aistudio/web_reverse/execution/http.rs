//! Playground HTTP execution in Rust with a bounded, cancellation-owned native proof process.
use std::sync::LazyLock;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::Semaphore;

use crate::error::GatewayError;
use crate::object_storage::gateway_object_storage;
use crate::protocol::aistudio_web;
use crate::routing::candidate::ProviderAccountPayload;
use crate::upstream::client::UpstreamClient;

mod audio;
mod auth;
mod bootstrap;
mod generation;
mod native;
mod parts;
mod response;
mod studio;
#[cfg(test)]
mod studio_tests;
mod transport;
mod wire;

/// A fixed, private failure code. Upstream text and inputs never travel with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fail(&'static str);

static PROOF_SLOTS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

fn failure(code: &str) -> GatewayError {
    let message = aistudio_web::deployment_error_message(code)
        .unwrap_or("AI Studio HTTP request failed; private details were omitted.");
    let mut error = GatewayError::service_unavailable(message)
        .with_provider(aistudio_web::AISTUDIO_WEB_REVERSE_ADAPTER)
        .with_code(code);
    // GenerateContent has no idempotency key: a lost response may still have generated.
    error.retryable = false;
    error.fallback_hint = crate::error::FallbackHint::Abort {
        reason: "AI Studio generation cannot be safely replayed.".to_string(),
    };
    error
}

fn admit_origin(base: &str) -> Result<(), GatewayError> {
    let url = url::Url::parse(base).map_err(|_| failure("aistudio_http_origin_invalid"))?;
    if url.scheme() != "https"
        || !matches!(url.host_str(), Some("aistudio.google.com" | "ai.studio"))
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return Err(failure("aistudio_http_origin_invalid"));
    }
    Ok(())
}

impl UpstreamClient {
    pub(crate) async fn execute_aistudio_http_text(
        &self,
        payload: &ProviderAccountPayload,
        model: &str,
        body: &Value,
    ) -> Result<Value, GatewayError> {
        self.execute_aistudio_http_content(payload, model, body, None)
            .await
    }

    pub(super) async fn execute_aistudio_http_content(
        &self,
        payload: &ProviderAccountPayload,
        model: &str,
        body: &Value,
        output_format: Option<&str>,
    ) -> Result<Value, GatewayError> {
        admit_origin(&payload.base_url)?;
        let timeout = self.timeout.min(Duration::from_secs(180));
        tokio::time::timeout(timeout, async {
            let _permit = PROOF_SLOTS
                .acquire()
                .await
                .map_err(|_| failure("aistudio_http_capacity_unavailable"))?;
            let key = payload
                .runtime_state_object_key
                .as_deref()
                .filter(|key| !key.trim().is_empty())
                .ok_or_else(|| failure("aistudio_http_cookie_import_required"))?;
            let storage =
                gateway_object_storage().map_err(|_| failure("aistudio_http_state_unavailable"))?;
            let bytes = storage
                .read_bytes_with_limit(key, 32768)
                .await
                .map_err(|_| failure("aistudio_http_state_unavailable"))?;
            let cookies: Value = serde_json::from_slice(&bytes)
                .map_err(|_| failure("aistudio_http_cookie_material_invalid"))?;
            let request = studio::StudioRequest {
                cookies: &cookies,
                body,
                model,
                timeout,
                output_format,
            };
            studio::run(request)
                .await
                .map_err(|Fail(code)| failure(code))
        })
        .await
        .map_err(|_| failure("aistudio_http_deadline_exceeded"))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_generation_failure_cannot_be_retried_or_rerouted() {
        let error = failure("aistudio_http_worker_failed");
        assert!(!error.retryable);
        assert!(matches!(
            error.fallback_hint,
            crate::error::FallbackHint::Abort { .. }
        ));
    }

    #[test]
    fn only_canonical_and_legacy_root_origins_are_admitted() {
        for base in ["https://aistudio.google.com", "https://ai.studio/"] {
            assert!(admit_origin(base).is_ok());
        }
        for base in [
            "http://aistudio.google.com",
            "https://aistudio.google.com.evil.example",
            "https://user:secret@aistudio.google.com",
            "https://aistudio.google.com/apps/id",
            "https://aistudio.google.com/?token=secret",
        ] {
            assert!(admit_origin(base).is_err());
        }
    }
}
