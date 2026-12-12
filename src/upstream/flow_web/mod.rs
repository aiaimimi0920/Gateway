//! Google Flow control plane is native HTTP. Generation has no browser/proof fallback.
mod catalog;
#[cfg(test)]
mod live_tests;
mod session;
mod snapshot;
#[cfg(test)]
mod tests;
mod transport;
#[cfg(test)]
mod video_once;
#[cfg(test)]
mod video_probe;
mod video_spec;
mod videos;
mod wire;

use crate::error::{FallbackHint, GatewayError};
use crate::routing::candidate::ProviderAccountPayload;
pub use snapshot::{FlowRead, FlowSnapshot};
use std::time::Duration;

pub(crate) fn failure(code: &str, message: &str) -> GatewayError {
    let mut error = GatewayError::service_unavailable(message)
        .with_provider("flow_web_compatible")
        .with_code(code);
    error.retryable = false;
    error.fallback_hint = FallbackHint::Abort {
        reason: message.into(),
    };
    error
}

pub fn generation_unavailable() -> GatewayError {
    failure("flow_web_fresh_proof_unavailable",
        "Google Flow 账号检查和模型报价不代表生成授权。当前没有通过验证的纯 HTTP 图片或视频生成通道；本次请求已在 Gateway 本地停止，未提交给 Google。")
}

pub async fn read_credits(
    client: &rquest::Client,
    payload: &ProviderAccountPayload,
) -> Result<u64, GatewayError> {
    let bytes = material(payload).await?;
    read_credits_bundle(client, &bytes).await
}

pub(crate) async fn inspect(
    client: &rquest::Client,
    payload: &ProviderAccountPayload,
    operation: FlowRead,
) -> Result<FlowSnapshot, GatewayError> {
    let bytes = material(payload).await?;
    let (text, _) = exchange(client, &bytes, operation).await?;
    snapshot::decode(operation, &text)
}

async fn material(payload: &ProviderAccountPayload) -> Result<Vec<u8>, GatewayError> {
    if payload.base_url.trim_end_matches('/') != "https://flow.google.com" {
        return Err(failure(
            "flow_web_origin_invalid",
            "Flow 仅接受官方 HTTPS 地址。",
        ));
    }
    let key = payload
        .runtime_state_object_key
        .as_deref()
        .filter(|key| {
            key.strip_prefix("credential-runtime/flow-web/")
                .and_then(|path| path.strip_suffix("/http-cookies.json"))
                .is_some_and(|id| {
                    !id.is_empty()
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                })
        })
        .ok_or_else(|| failure("flow_web_session_missing", "请先导入 Google Flow 账号。"))?;
    crate::object_storage::gateway_object_storage()
        .map_err(|_| failure("flow_web_session_unavailable", "无法读取 Flow 凭据对象。"))?
        .read_bytes_with_limit(key, 32768)
        .await
        .map_err(|_| failure("flow_web_session_unavailable", "无法读取 Flow 凭据对象。"))
}

pub(crate) async fn read_credits_bundle(
    client: &rquest::Client,
    bytes: &[u8],
) -> Result<u64, GatewayError> {
    verified_session(client, bytes)
        .await
        .map(|(credits, _)| credits)
}

pub(crate) async fn verify_import_bundle(
    client: &rquest::Client,
    bytes: &[u8],
) -> Result<Vec<u8>, GatewayError> {
    verified_session(client, bytes).await?.1.bundle_bytes()
}

async fn verified_session(
    client: &rquest::Client,
    bytes: &[u8],
) -> Result<(u64, session::FlowCookies), GatewayError> {
    let (text, cookies) = exchange(client, bytes, FlowRead::Credits).await?;
    let data = wire::response(FlowRead::Credits, &text)?;
    Ok((snapshot::credits(&data)?, cookies))
}

async fn exchange(
    client: &rquest::Client,
    bytes: &[u8],
    operation: FlowRead,
) -> Result<(String, session::FlowCookies), GatewayError> {
    let mut cookies = session::FlowCookies::from_bundle(bytes)?;
    let data = tokio::time::timeout(
        Duration::from_secs(45),
        transport::read(client, &mut cookies, operation),
    )
    .await
    .map_err(|_| failure("flow_web_deadline_exceeded", "Flow HTTP 只读验证超时。"))??;
    Ok((data, cookies))
}
