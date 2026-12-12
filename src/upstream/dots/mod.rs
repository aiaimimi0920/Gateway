//! ASB 原生线程执行器：有界进程内续轮，以及与客户端共同轮询的原生事件流。
#[cfg(not(feature = "line-dots-cloud-session-api"))]
mod disabled;
#[cfg(feature = "line-dots-cloud-session-api")]
mod errors;
#[cfg(feature = "line-dots-cloud-session-api")]
mod events;
#[cfg(feature = "line-dots-cloud-session-api")]
mod history;
#[cfg(feature = "line-dots-cloud-session-api")]
mod live;
#[cfg(feature = "line-dots-cloud-session-api")]
mod output;
#[cfg(feature = "line-dots-cloud-session-api")]
mod runtime;
#[cfg(feature = "line-dots-cloud-session-api")]
pub(crate) mod search;
#[cfg(feature = "line-dots-cloud-session-api")]
mod state;
#[cfg(feature = "line-dots-cloud-session-api")]
mod tool_image_bridge;
#[cfg(feature = "line-dots-cloud-session-api")]
mod tool_image_history;
#[cfg(feature = "line-dots-cloud-session-api")]
mod transport;

use crate::{
    error::{FallbackHint, GatewayError},
    protocol::canonical::{CanonicalRelayRequest, CanonicalRelayResponse},
    routing::candidate::ProviderAccountPayload,
    upstream::response_types::UpstreamStreamingResponse,
};
use std::time::Duration;

#[cfg(not(feature = "line-dots-cloud-session-api"))]
pub(crate) use disabled::{fetch_models, Runtime};
#[cfg(feature = "line-dots-cloud-session-api")]
pub(crate) use state::Runtime;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ContinuationPin {
    pub provider_account_id: String,
    pub credential_id: Option<String>,
    pub model: String,
}

pub(crate) fn stop(mut error: GatewayError) -> GatewayError {
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: "Gateway does not retry or fall back after Dots RPC errors.".into(),
    };
    error
}

#[cfg(feature = "line-dots-cloud-session-api")]
fn failure(code: &'static str, message: &'static str) -> GatewayError {
    let mut error = stop(GatewayError::server_error(message).with_code(code));
    error.http_status = Some(502);
    error
}

fn invalid(code: &'static str, message: &'static str) -> GatewayError {
    stop(GatewayError::bad_request(message).with_code(code))
}

#[cfg(feature = "line-dots-cloud-session-api")]
impl Runtime {
    pub(crate) async fn execute(
        &self,
        http: &rquest::Client,
        timeout: Duration,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        request: &CanonicalRelayRequest,
        model: &str,
    ) -> Result<CanonicalRelayResponse, GatewayError> {
        self.execute_at(
            http,
            timeout,
            provider_account_id,
            payload,
            request,
            model,
            &format!("{}/grpc", crate::protocol::dots::BASE_URL),
        )
        .await
    }

    pub(crate) async fn execute_stream(
        &self,
        http: &rquest::Client,
        timeout: Duration,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        request: &CanonicalRelayRequest,
        model: &str,
    ) -> Result<UpstreamStreamingResponse, GatewayError> {
        let endpoint = format!("{}/grpc", crate::protocol::dots::BASE_URL);
        #[cfg(test)]
        let endpoint = STREAM_TEST_ENDPOINT
            .try_with(Clone::clone)
            .unwrap_or(endpoint);
        self.execute_stream_at(
            http,
            timeout,
            provider_account_id,
            payload,
            request,
            model,
            &endpoint,
        )
        .await
    }

    pub(crate) async fn execute_json(
        &self,
        http: &rquest::Client,
        timeout: Duration,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        request: &CanonicalRelayRequest,
        model: &str,
    ) -> Result<serde_json::Value, GatewayError> {
        self.execute_json_at(
            http,
            timeout,
            provider_account_id,
            payload,
            request,
            model,
            &format!("{}/grpc", crate::protocol::dots::BASE_URL),
        )
        .await
    }
}

#[cfg(feature = "line-dots-cloud-session-api")]
pub(crate) async fn fetch_models(
    http: &rquest::Client,
    timeout: Duration,
    payload: &ProviderAccountPayload,
) -> Result<Vec<String>, GatewayError> {
    let rpc = transport::Rpc::new(
        http,
        timeout,
        payload,
        &format!("{}/grpc", crate::protocol::dots::BASE_URL),
    )?;
    models(&rpc).await
}

#[cfg(feature = "line-dots-cloud-session-api")]
async fn models(rpc: &transport::Rpc) -> Result<Vec<String>, GatewayError> {
    let result = rpc
        .discovery("ListModels", serde_json::json!({"limit":100}))
        .await?;
    parse_models(&result)
}

#[cfg(feature = "line-dots-cloud-session-api")]
fn parse_models(result: &serde_json::Value) -> Result<Vec<String>, GatewayError> {
    let values = result
        .pointer("/data/values")
        .and_then(serde_json::Value::as_array)
        .filter(|values| values.len() <= 1000)
        .ok_or_else(|| failure("dots_models_invalid", "Dots 模型目录格式无效。"))?;
    let mut models = Vec::new();
    for entry in values {
        if entry.get("hidden").and_then(serde_json::Value::as_bool) == Some(true) {
            continue;
        }
        let model = entry
            .get("id")
            .or_else(|| entry.get("model"))
            .and_then(serde_json::Value::as_str)
            .and_then(crate::protocol::model_declaration::bounded_model_label)
            .ok_or_else(|| failure("dots_models_invalid", "Dots 模型标识无效。"))?;
        if !models.contains(&model) {
            models.push(model);
        }
    }
    if models.is_empty() {
        return Err(failure(
            "dots_models_empty",
            "Dots 未返回可见模型；不使用静态替代目录。",
        ));
    }
    Ok(models)
}

#[cfg(all(test, feature = "line-dots-cloud-session-api"))]
tokio::task_local! { static STREAM_TEST_ENDPOINT: String; }

#[cfg(all(test, feature = "line-dots-cloud-session-api"))]
mod tests;
