//! Early native JSON dispatch for typed product executors.
use super::*;

pub(super) async fn try_execute_native(
    client: &UpstreamClient,
    payload: &ProviderAccountPayload,
    executor: &str,
    req: &CanonicalRelayRequest,
    model: &str,
    extra_headers: Option<&std::collections::HashMap<String, String>>,
) -> Option<Result<Value, GatewayError>> {
    if crate::protocol::opencode::native_selected(payload, req.endpoint_kind) {
        return Some(
            Box::pin(crate::protocol::opencode::execute_native(
                client,
                payload,
                req,
                model,
                extra_headers,
            ))
            .await,
        );
    }
    if crate::protocol::commandcode::owns_payload(payload) {
        return Some(
            crate::protocol::commandcode::native_json::execute(client, payload, req, model).await,
        );
    }
    if crate::protocol::sensenova::native_selected(payload, req.endpoint_kind) {
        return Some(
            Box::pin(crate::protocol::sensenova::execute_native(
                client, payload, req, model,
            ))
            .await,
        );
    }
    if crate::protocol::amd_radeon::native_selected(payload, req.endpoint_kind) {
        return Some(
            Box::pin(crate::protocol::amd_radeon::execute_native(
                client, payload, req, model,
            ))
            .await,
        );
    }
    if crate::protocol::sap_aicore::native_responses::selected(payload, req.endpoint_kind) {
        return Some(
            Box::pin(crate::protocol::sap_aicore::native_responses::execute(
                client, payload, req, model,
            ))
            .await,
        );
    }
    if crate::protocol::sap_aicore::orchestration::native_selected(payload, req.endpoint_kind) {
        return Some(
            Box::pin(crate::protocol::sap_aicore::orchestration::execute_native(
                client, payload, req, model,
            ))
            .await,
        );
    }
    if executor == crate::protocol::luma_agents::ADAPTER {
        return Some(
            crate::upstream::luma_agents::execute(
                &client.http,
                client.timeout,
                payload,
                req,
                model,
            )
            .await,
        );
    }
    None
}
