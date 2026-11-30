//! Native OpenCode stateless `/openai/v1/responses` support for Console and Go.
use super::*;
use crate::protocol::responses::native_admission::valid_terminal;
use serde_json::Value;

pub(crate) fn selected(payload: &ProviderAccountPayload, endpoint: EndpointKind) -> bool {
    owns_payload(payload) && endpoint == EndpointKind::Responses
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
    for key in [
        "previous_response_id",
        "conversation",
        "context_management",
        "prompt",
    ] {
        if !req.raw_body[key].is_null() {
            return Err(abort_bad_request(
                "opencode_stateful_responses_unsupported",
                format!("OpenCode stateless Responses does not support '{key}'."),
            ));
        }
    }
    let body = crate::protocol::native_text_request::pack(req, model, stream, invalid)?;
    validate_wire(&body)?;
    let plan = RequestPlan {
        method: rquest::Method::POST,
        url: format!("{}/responses", prod.base_url()),
        query: vec![],
        body: Some(body),
        response_kind: EndpointKind::Responses,
    };
    validate_plan(payload, &plan)?;
    Ok(plan)
}

fn validate_wire(body: &Value) -> Result<(), GatewayError> {
    if ["store", "background"]
        .iter()
        .any(|key| body.get(key).is_some_and(|v| v != false))
        || [
            "previous_response_id",
            "conversation",
            "context_management",
            "prompt",
            "mcp_servers",
        ]
        .iter()
        .any(|key| !body[key].is_null())
        || body.get("tools").is_some_and(|tools| {
            tools
                .as_array()
                .is_none_or(|items| items.iter().any(|tool| tool["type"] != "function"))
        })
        || !tool_choice_supported(&body["tool_choice"])
    {
        return Err(invalid());
    }
    match &body["input"] {
        Value::String(_) => Ok(()),
        Value::Array(items) if items.iter().all(input_item_supported) => Ok(()),
        _ => Err(invalid()),
    }
}

fn tool_choice_supported(choice: &Value) -> bool {
    choice.is_null()
        || matches!(choice.as_str(), Some("auto" | "required" | "none"))
        || (choice["type"] == "function" && nonempty(&choice["name"]))
}

fn input_item_supported(item: &Value) -> bool {
    match item.get("type") {
        Some(kind) if kind == "function_call" => {
            nonempty(&item["call_id"]) && nonempty(&item["name"]) && item["arguments"].is_string()
        }
        Some(kind) if kind == "function_call_output" => {
            nonempty(&item["call_id"]) && content_supported(&item["output"])
        }
        Some(kind) if kind == "reasoning" => true,
        None | Some(Value::Null) => nonempty(&item["role"]) && content_supported(&item["content"]),
        Some(kind) if kind == "message" => {
            nonempty(&item["role"]) && content_supported(&item["content"])
        }
        _ => false,
    }
}

fn content_supported(content: &Value) -> bool {
    content.is_string()
        || content.as_array().is_some_and(|parts| {
            parts.iter().all(|part| match part["type"].as_str() {
                Some("input_text" | "output_text") => part["text"].is_string(),
                Some("refusal") => part["refusal"].is_string(),
                Some("input_image") => {
                    part["file_id"].is_null()
                        && part["image_url"].as_str().is_some_and(|url| {
                            url.starts_with("data:image/")
                                || url::Url::parse(url).is_ok_and(|u| {
                                    matches!(u.scheme(), "https" | "http") && u.has_host()
                                })
                        })
                }
                _ => false,
            })
        })
}

fn nonempty(value: &Value) -> bool {
    value.as_str().is_some_and(|s| !s.trim().is_empty())
}

pub(crate) async fn read(response: rquest::Response) -> Result<Value, GatewayError> {
    let bytes = crate::protocol::upstream_body::collect_bounded_upstream_body(
        response,
        "OpenCode Responses",
    )
    .await
    .map_err(|_| response_error())?;
    let body = crate::protocol::unique_json::parse(&bytes).map_err(|_| response_error())?;
    if body["object"] != "response" || !body["output"].is_array() || !valid_terminal(&body) {
        return Err(response_error());
    }
    Ok(body)
}

pub(crate) fn guard<S, E>(
    stream: S,
    model: String,
) -> impl futures::Stream<Item = Result<bytes::Bytes, E>> + Send
where
    S: futures::Stream<Item = Result<bytes::Bytes, E>> + Send + 'static,
    E: From<crate::protocol::stream_error::ProtocolStreamError> + Send + 'static,
{
    let mut id = None::<String>;
    crate::protocol::responses::native_stream::guard(
        stream,
        model,
        false,
        move |value, kind, terminal| {
            let body = &value["response"];
            if kind == "response.created" {
                if id.is_some() {
                    return false;
                }
                id = body["id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                return id.is_some();
            }
            !terminal || (id.as_deref().is_some_and(|id| body["id"] == id) && valid_terminal(body))
        },
        || {
            crate::protocol::stream_error::ProtocolStreamError::classified(
                "invalid_opencode_stream: incomplete or invalid Responses stream",
                response_error(),
            )
        },
    )
}
