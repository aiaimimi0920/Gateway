//! Native OpenCode `/anthropic/v1/messages` support for Console and Go.
use super::*;
use crate::protocol::anthropic;
use serde_json::Value;

pub(crate) fn selected(payload: &ProviderAccountPayload, endpoint: EndpointKind) -> bool {
    owns_payload(payload) && endpoint == EndpointKind::Messages
}

pub(crate) fn plan(
    payload: &ProviderAccountPayload,
    req: &CanonicalRelayRequest,
    model: &str,
    stream: bool,
) -> Result<RequestPlan, GatewayError> {
    let prod = product(payload).ok_or_else(invalid)?;
    catalog::ensure_model_callable(prod, model)?;
    validate_request(payload, req)?;
    let body = crate::protocol::native_text_request::pack(req, model, stream, invalid)?;
    if body.get("mcp_servers").is_some_and(|v| !v.is_null()) {
        return Err(abort_bad_request(
            "opencode_messages_mcp_unsupported",
            "OpenCode /anthropic/v1/messages does not support server-side mcp_servers.",
        ));
    }
    if body.get("tools").is_some_and(|tools| {
        !tools.is_null()
            && tools.as_array().is_none_or(|items| {
                items.iter().any(|tool| {
                    !tool.get("type").is_none_or(|kind| kind == "custom")
                        || !tool["name"]
                            .as_str()
                            .is_some_and(|name| !name.trim().is_empty())
                        || !tool["input_schema"].is_object()
                })
            })
    }) {
        return Err(invalid());
    }
    validate_media_blocks(&body)?;
    let plan = RequestPlan {
        method: rquest::Method::POST,
        url: prod.messages_url().into(),
        query: vec![],
        body: Some(body),
        response_kind: EndpointKind::Messages,
    };
    validate_plan(payload, &plan)?;
    Ok(plan)
}

fn validate_media_blocks(body: &Value) -> Result<(), GatewayError> {
    fn parts(value: &Value) -> impl Iterator<Item = &Value> {
        value.as_array().into_iter().flatten()
    }
    let blocks = parts(&body["messages"])
        .flat_map(|message| parts(&message["content"]))
        .flat_map(|block| {
            std::iter::once(block).chain(
                (block["type"] == "tool_result")
                    .then(|| parts(&block["content"]))
                    .into_iter()
                    .flatten(),
            )
        });
    for block in blocks {
        match block["type"].as_str() {
            Some("image")
                if !matches!(block["source"]["type"].as_str(), Some("base64" | "url")) =>
            {
                return Err(invalid());
            }
            Some("audio" | "video") => return Err(invalid()),
            _ => {}
        }
    }
    Ok(())
}

pub(crate) async fn read(response: rquest::Response) -> Result<Value, GatewayError> {
    let bytes = crate::protocol::upstream_body::collect_bounded_upstream_body(
        response,
        "OpenCode Messages",
    )
    .await
    .map_err(|_| response_error())?;
    let body = crate::protocol::unique_json::parse(&bytes).map_err(|_| response_error())?;
    anthropic::native_admission::validate(&body).map_err(|_| response_error())?;
    Ok(body)
}

pub(crate) fn stream_error() -> crate::protocol::stream_error::ProtocolStreamError {
    crate::protocol::stream_error::ProtocolStreamError::classified(
        "invalid_opencode_stream: incomplete or invalid Messages stream",
        response_error(),
    )
}
