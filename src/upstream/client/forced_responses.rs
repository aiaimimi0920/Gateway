//! Do not build the multi-provider future for direct Codex SSE aggregation.
//! In Windows debug builds its construction can exhaust the worker stack.
use super::*;
use std::collections::HashMap;

impl UpstreamClient {
    pub(super) async fn execute_buffered_dispatch(
        &self,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        req: &CanonicalRelayRequest,
        model: &str,
        extra_headers: Option<&HashMap<String, String>>,
    ) -> Result<CanonicalRelayResponse, GatewayError> {
        if req.endpoint_kind == EndpointKind::Responses
            && payload.prefers_forced_streaming_responses(req.endpoint_kind)
            && Self::codex_responses_transport(payload, model, req.requested_model.as_deref())
        {
            crate::protocol::lobsterai::management_boundary::reject_generic(payload)?;
            let flow = crate::protocol::call_flow::prepare(payload)?;
            let prepared = flow.payload.as_ref();
            if flow.executor == "direct_http"
                && prepared.prefers_forced_streaming_responses(req.endpoint_kind)
                && Self::codex_responses_transport(prepared, model, req.requested_model.as_deref())
                && !crate::upstream::grok_web::owns_payload(prepared)
            {
                crate::protocol::bedrock_turn::validate_request(prepared, req)?;
                crate::protocol::vertex_express::validate_request(prepared, req, model)?;
                crate::protocol::vertex_oauth::business::validate_request(prepared, req, model)?;
                return self
                    .execute_forced_responses(prepared, req, model, extra_headers)
                    .await;
            }
        }
        self.boxed_provider_dispatch(provider_account_id, payload, req, model, extra_headers)
            .await
    }

    // Keep construction out of the polling frame even in unoptimized builds.
    fn boxed_provider_dispatch<'a>(
        &'a self,
        provider_account_id: &'a str,
        payload: &'a ProviderAccountPayload,
        req: &'a CanonicalRelayRequest,
        model: &'a str,
        extra_headers: Option<&'a HashMap<String, String>>,
    ) -> std::pin::Pin<
        Box<impl std::future::Future<Output = Result<CanonicalRelayResponse, GatewayError>> + 'a>,
    > {
        Box::pin(self.execute_with_provider_account_id_inner(
            provider_account_id,
            payload,
            req,
            model,
            extra_headers,
        ))
    }

    pub(super) async fn execute_forced_responses(
        &self,
        payload: &ProviderAccountPayload,
        req: &CanonicalRelayRequest,
        model: &str,
        extra_headers: Option<&HashMap<String, String>>,
    ) -> Result<CanonicalRelayResponse, GatewayError> {
        if chatgpt_official_api_modular::supports_forced_streaming_accumulate(
            payload,
            req.endpoint_kind,
        ) {
            return self
                .execute_chatgpt_official_forced_streaming_accumulate(
                    payload,
                    req,
                    model,
                    extra_headers,
                )
                .await;
        }
        let plan = Self::build_request_plan(payload, req, model, true)?;
        let headers = build_inference_headers(payload, req, model, extra_headers);
        debug!(url = %plan.url, model, endpoint = ?req.endpoint_kind,
            "sending upstream request (openai-family text bridge: forced streaming + accumulate)");
        let response = self
            .send_profiled_plan_with_context(payload, &plan, headers, extra_headers)?
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(crate::upstream::response_error::classify_response_error(
                response,
                &payload.adapter,
                "upstream HTTP error body",
            )
            .await);
        }
        responses::accumulate_responses_stream(response, model).await
    }
}
