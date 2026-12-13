//! Manual, read-only account inspection; never a text test or a model-health update.
use super::{credential_probe_checked_at, CredentialProbeResponse};
use crate::{
    provider_runtime::ProviderPayloadProbeStatus as Status,
    routing::config::CredentialProbeTarget,
    state::AppState,
    upstream::flow_web::{self, FlowRead},
};

pub(super) fn owns(target: &CredentialProbeTarget) -> bool {
    target.payload.adapter == "flow_web_compatible"
}

pub(super) async fn read(
    state: &AppState,
    target: &CredentialProbeTarget,
    operation: FlowRead,
) -> CredentialProbeResponse {
    let probe_point = match operation {
        FlowRead::Credits => "flow_web_credits",
        FlowRead::Projects => "flow_web_projects",
        FlowRead::Models => "flow_web_models",
        FlowRead::Videos(_) => "flow_web_videos",
        FlowRead::Video { .. } => "flow_web_video",
    };
    let (status, message, flow_web) = if !target.enabled {
        (
            Status::Unsupported,
            "账号已停用，未发送请求。".to_owned(),
            None,
        )
    } else if state.lifecycle.model_circuits.network_blocked() {
        (
            Status::Unsupported,
            "网络暂不可用，未发送请求。".to_owned(),
            None,
        )
    } else {
        match flow_web::inspect(state.upstream_client.client(), &target.payload, operation).await {
            Ok(snapshot) => (
                Status::Passed,
                "Google Flow 只读查询通过；未执行图片或视频生成。".to_owned(),
                Some(snapshot),
            ),
            Err(error) => (
                Status::Failed,
                format!(
                    "{} ({})",
                    error.message,
                    error.code.as_deref().unwrap_or("flow_web_read_failed")
                ),
                None,
            ),
        }
    };
    CredentialProbeResponse {
        provider_id: target.provider_id.clone(),
        credential_id: target.credential_id.clone(),
        checked_at: credential_probe_checked_at(),
        probe_point: probe_point.into(),
        status,
        message,
        flow_web,
        health_recovery: None,
        assessment: None,
    }
}
