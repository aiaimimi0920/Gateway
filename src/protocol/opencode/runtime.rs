//! Anonymous inference owns its framing and request-local response tool authorization.
use super::*;
use crate::protocol::stream_error::StreamError;
use crate::upstream::{client::UpstreamClient, response_types::UpstreamStreamingResponse};
use futures::TryStreamExt;

pub(crate) fn free_selected(payload: &ProviderAccountPayload, endpoint: EndpointKind) -> bool {
    product(payload) == Some(Product::Free)
        && matches!(
            endpoint,
            EndpointKind::ChatCompletions | EndpointKind::Responses | EndpointKind::Messages
        )
}

pub(crate) async fn execute_stream(
    client: &UpstreamClient,
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
    context: Option<&HashMap<String, String>>,
) -> Result<UpstreamStreamingResponse, GatewayError> {
    let plan = UpstreamClient::build_request_plan(payload, req, model, true)?;
    let mut headers =
        crate::upstream::headers::build_inference_headers(payload, req, model, context);
    let framed = headers::finalize(payload, &plan, &mut headers, context)?;
    let plan = framed.plan.as_ref().ok_or_else(invalid)?;
    let renames = framed.renames.ok_or_else(invalid)?;
    #[cfg(test)]
    let local = test_support::transport_plan(payload, plan);
    #[cfg(test)]
    let plan = local.as_ref().unwrap_or(plan);
    let (headers, order) = cli_identity::order(headers);
    let streaming = crate::upstream::common::is_streaming_request(plan, &headers);
    let builder = cli_transport::apply(client.send_plan(plan, headers), order);
    let response = crate::upstream::profiled_request::Pending::new(
        builder,
        payload.canonical_adapter(),
        false,
        client.timeout,
    )?
    .with_streaming(streaming)
    .send()
    .await?;
    if !response.status().is_success() {
        return Err(crate::upstream::response_error::classify_response_error(
            response,
            FREE_PROFILE,
            "OpenCode anonymous inference HTTP error",
        )
        .await);
    }
    Ok(UpstreamStreamingResponse::NativeEvents(
        free_tier::stream::restore(
            Box::pin(response.bytes_stream().map_err(StreamError::Transport)),
            renames.wire,
            renames.table,
        ),
    ))
}
