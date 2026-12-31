//! A routing-ready discovery attempt uses the inference request planner and
//! header builder. Tentative capability evidence is local to the probe.
use super::{registry, DiscoveredProtocol as P, ProtocolCapability};
use crate::{
    protocol::{self, canonical::CanonicalRelayRequest},
    routing::candidate::ProviderAccountPayload,
    upstream::{client::UpstreamClient, common, headers},
};
use rquest::header::{HeaderMap, HeaderValue, ACCEPT};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub(super) struct ProbeConfig<'a> {
    pub key: &'a str,
    pub account: Option<&'a ProviderAccountPayload>,
}

fn base_payload(protocol: P, base: &str, config: ProbeConfig<'_>) -> ProviderAccountPayload {
    let adapter = match protocol {
        P::Messages => "anthropic_compatible",
        P::DashscopeText => "dashscope_compatible",
        P::DashscopeMultimodal => "dashscope_multimodal_compatible",
        _ => "openai_compatible",
    };
    let mut payload = config.account.cloned().unwrap_or_else(|| {
        serde_json::from_value(json!({
            "adapter": adapter, "base_url": base, "api_key": config.key,
        }))
        .expect("static generic account payload")
    });
    payload.base_url = base.to_owned();
    payload.api_key = config.key.to_owned();
    payload.adapter = adapter.to_owned();
    payload
}

/// Directory access has no inference body or request context. A generic API
/// key is not proof that its owner is an official CLI.
pub(super) fn headers(protocol: P, key: &str) -> HeaderMap {
    let payload = base_payload(protocol, "", ProbeConfig { key, account: None });
    headers::build_upstream_headers(&payload)
}

pub(super) fn catalogue_headers(
    protocol: P,
    base: &str,
    config: ProbeConfig<'_>,
) -> anyhow::Result<HeaderMap> {
    let payload = base_payload(protocol, base, config);
    let flow = protocol::call_flow::prepare(&payload)
        .map_err(|_| anyhow::anyhow!("Configured adapter cannot prepare directory request."))?;
    anyhow::ensure!(
        flow.executor == "direct_http",
        "Specialized executor requires its own directory."
    );
    Ok(headers::build_upstream_headers(flow.payload.as_ref()))
}

fn normalize(protocol: P, body: Value, stream: bool) -> anyhow::Result<CanonicalRelayRequest> {
    let result = match protocol {
        P::ChatCompletions => protocol::openai::normalize_chat_completions(body),
        P::Responses => protocol::responses::normalize_responses(body),
        P::Messages => protocol::anthropic::normalize_messages(body),
        P::DashscopeText | P::DashscopeMultimodal => {
            protocol::dashscope::normalize(body, protocol == P::DashscopeMultimodal, stream)
        }
        _ => anyhow::bail!("Discovery-only protocol has no inference planner."),
    };
    result.map_err(|_| anyhow::anyhow!("Probe request normalization rejected."))
}

pub(super) fn build(
    client: &rquest::Client,
    base: &str,
    model: &str,
    protocol: P,
    config: ProbeConfig<'_>,
    stream: bool,
    prompt: &str,
) -> anyhow::Result<rquest::RequestBuilder> {
    let (path, mut body) = registry::request_with_prompt(protocol, model, prompt);
    let endpoint = format!("{base}{path}");
    if stream {
        body["stream"] = Value::Bool(true);
    }
    if !protocol.routing_ready() {
        // Discovery-only evidence must never acquire a runtime routing claim.
        return Ok(registry::authenticate(
            client.post(endpoint).json(&body),
            protocol,
            config.key,
        ));
    }
    let mut payload = base_payload(protocol, base, config);
    let capability = ProtocolCapability {
        protocol,
        api_base: base.to_owned(),
        verified_models: vec![],
        failed_models: vec![],
    };
    // Match request-local selection used if this candidate is verified.
    // No capability is written before a valid reply.
    capability.apply(&mut payload);
    payload.discovered_protocols = vec![capability];
    let flow = protocol::call_flow::prepare(&payload)
        .map_err(|_| anyhow::anyhow!("Configured adapter cannot prepare probe."))?;
    anyhow::ensure!(
        flow.executor == "direct_http",
        "Specialized executor requires its own probe."
    );
    let payload = flow.payload.as_ref();
    let req = normalize(protocol, body, stream)?;
    let plan = UpstreamClient::build_request_plan(payload, &req, model, stream)
        .map_err(|_| anyhow::anyhow!("Inference request planner rejected probe."))?;
    // A bridge to a different native wire is not proof of this candidate.
    // Also forbid arbitrary configured paths or cross-origin plan redirects.
    anyhow::ensure!(
        plan.url == endpoint,
        "Inference plan did not target the candidate wire."
    );
    let mut headers = headers::build_inference_headers(payload, &req, model, None);
    if stream {
        headers.insert(ACCEPT, HeaderValue::from_static("text/event-stream"));
    }
    Ok(common::build_request_builder_from_plan(
        client,
        super::REQUEST_TIMEOUT,
        &plan,
        headers,
    ))
}
