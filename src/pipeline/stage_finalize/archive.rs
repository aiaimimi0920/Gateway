//! Compatibility for explicit snapshots. Live finalizers never enqueue plaintext archives.
use super::*;

pub(super) fn build_archive_request_payload_from_ctx(ctx: &PipelineContext) -> Value {
    json!({
        "canonicalRequest": serde_json::to_value(&ctx.canonical_req).unwrap_or(Value::Null),
        "selected": {
            "providerAccountId": ctx.selected_provider_id.clone(),
            "providerCredentialRef": ctx.selected_provider_credential_id.clone(),
            "protocolProfile": ctx.selected_protocol_profile.clone(),
            "executionMode": ctx.selected_execution_mode.clone(),
            "resolvedModel": ctx.resolved_model.clone(),
        },
    })
}

#[cfg(test)]
mod copilot_status_tests {
    use super::*;

    #[test]
    fn copilot_sender_archive_input_preserves_explicit_unknown_and_http_observations() {
        let request = crate::protocol::openai::normalize_chat_completions(json!({
            "model":"synthetic", "messages":[{"role":"user","content":"hello"}]
        }))
        .unwrap();
        let mut ctx = PipelineContext::new(request, None);
        for (observed, expected) in [
            (None, Some(200)),
            (Some(Some(201)), Some(201)),
            (Some(None), None),
        ] {
            ctx.observed_upstream_status = observed;
            let input = snapshot_request_audit_without_payload(&ctx);
            assert_eq!(
                input.observed_upstream_status.unwrap_or(Some(200)),
                expected
            );
            assert!(input.request_payload.is_null());
            assert!(snapshot_request_audit(&ctx).request_payload["canonicalRequest"].is_object());
        }
    }
}
