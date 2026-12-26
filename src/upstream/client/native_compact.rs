//! Compact request planning: same governed route/credential, distinct operation.
use super::*;
use crate::upstream::common::RequestPlan;

#[cfg(test)]
#[path = "native_compact_tests.rs"]
mod tests;

pub(super) fn unsupported() -> GatewayError {
    GatewayError::bad_request(
        "Compact requires a compact-capable native Responses route without tool conversion",
    )
    .with_code("responses_native_compact_required")
}

impl UpstreamClient {
    /// A client fingerprint or Responses discovery alone does not advertise compact.
    /// Check the actual target after model/protocol selection, not a provider label.
    fn window_target(
        payload: &ProviderAccountPayload,
        req: &CanonicalRelayRequest,
        model: &str,
    ) -> Result<url::Url, GatewayError> {
        if !cfg!(feature = "family-openai-compatible-official-api")
            || !Self::native_codex_transport(payload, req, model)
            || !matches!(payload.auth_mode.as_deref(), None | Some("bearer"))
            || crate::protocol::minimax::owns_payload(payload)
            || crate::protocol::together::owns_payload(payload)
            || crate::protocol::zenmux::owns_payload(payload)
            || azure_openai_upstream::owns_payload(payload)
            || qwen_official_api_modular::owns_payload(payload)
        {
            return Err(unsupported());
        }
        let base = payload.base_url.trim_end_matches('/');
        let path = crate::upstream::common::responses_path(payload);
        let url = url::Url::parse(&format!("{base}{path}")).map_err(|_| unsupported())?;
        let endpoint = url.path().trim_end_matches('/');
        let official = url.scheme() == "https"
            && url.port().is_none()
            && matches!(
                (url.host_str(), endpoint),
                (Some("chatgpt.com"), "/backend-api/codex/responses")
                    | (Some("api.openai.com"), "/v1/responses")
            );
        if !payload
            .call_flow
            .and_then(|flow| flow.native_compact)
            .unwrap_or(official)
            || !matches!(url.scheme(), "https" | "http")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || !endpoint.ends_with("/responses")
            || !path.starts_with('/')
            || base.contains(['?', '#'])
        {
            return Err(unsupported());
        }
        Ok(url)
    }

    /// Preflight the exact planner used by the selected operation. A continuation
    /// is still create (including forced SSE accumulation), never another compact.
    pub(crate) fn plan_native_window(
        payload: &ProviderAccountPayload,
        req: &CanonicalRelayRequest,
        model: &str,
        compact: bool,
    ) -> Result<RequestPlan, GatewayError> {
        if compact {
            return plan(payload, req, model);
        }
        Self::window_target(payload, req, model)?;
        let stream = req.stream || payload.prefers_forced_streaming_responses(req.endpoint_kind);
        let plan = Self::build_request_plan(payload, req, model, stream)?;
        if plan.response_kind != EndpointKind::Responses
            || !plan.body.as_ref().is_some_and(|body| {
                responses::preserves_replayed_input(&req.raw_body["input"], &body["input"])
            })
        {
            return Err(unsupported());
        }
        Ok(plan)
    }
}

pub(super) fn decode_reply(bytes: &[u8]) -> Result<Value, GatewayError> {
    let reply: Value = serde_json::from_slice(bytes).map_err(|_| invalid_reply())?;
    // Some Codex backends only provide `output`. Never accept a create response
    // or reconstruct the window: unknown sibling items and fields are opaque.
    if reply
        .get("object")
        .is_none_or(|kind| kind == "response.compaction")
        && reply["output"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                item["type"] == "compaction"
                    && item["encrypted_content"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty())
            })
        })
    {
        return Ok(reply);
    }
    Err(invalid_reply())
}

fn invalid_reply() -> GatewayError {
    // An HTTP success can already have been charged. Do not replay malformed output.
    let mut error = GatewayError::server_error("Invalid native compact response window")
        .with_code("invalid_native_compact_response");
    error.http_status = Some(502);
    error.retryable = false;
    error.fallback_hint = crate::error::FallbackHint::Abort {
        reason: "Invalid compact response".into(),
    };
    error
}

pub(super) fn plan(
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
) -> Result<RequestPlan, GatewayError> {
    if req.stream || req.raw_body.get("stream").is_some() {
        return Err(unsupported());
    }
    let flow = crate::protocol::call_flow::prepare(payload)?;
    let payload = flow.payload.as_ref();
    let mut url = UpstreamClient::window_target(payload, req, model)?;
    crate::protocol::lobsterai::management_boundary::reject_generic(payload)?;
    crate::protocol::bedrock_turn::validate_request(payload, req)?;
    crate::upstream::bedrock_auth::validate_adapter(payload)?;
    crate::protocol::dashscope::validate_bridge(req)?;
    url.set_path(&format!("{}/compact", url.path().trim_end_matches('/')));
    let mut body = req.raw_body.clone();
    let map = body
        .as_object_mut()
        .ok_or_else(|| GatewayError::bad_request("Compact body must be an object"))?;
    map.insert("model".into(), Value::String(model.to_owned()));
    // Provider defaults are shared with create; only compact-valid defaults apply.
    // Unknown caller fields are retained for forward protocol compatibility.
    if let Some(extra) = &payload.extra_body {
        for key in [
            "instructions",
            "prompt_cache_key",
            "prompt_cache_options",
            "prompt_cache_retention",
            "service_tier",
        ] {
            if let Some(value) = extra.get(key) {
                map.entry(key.to_owned()).or_insert_with(|| value.clone());
            }
        }
    }
    responses::normalize_compact_input(&mut body)?;
    responses::NativeModes::adapt_fast(req, url.as_str(), &mut body);
    Ok(RequestPlan {
        method: Method::POST,
        url: url.into(),
        query: Vec::new(),
        body: Some(body),
        response_kind: EndpointKind::Responses,
    })
}
