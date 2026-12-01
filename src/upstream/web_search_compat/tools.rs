//! Only optional hosted search may be omitted; no synthetic function, result or history.
use crate::error::GatewayError;
use serde_json::Value;

pub(super) fn search(tool: &Value) -> bool {
    tool["type"] == "web_search"
}

fn unsupported() -> GatewayError {
    GatewayError::bad_request(
        "This upstream Responses model rejected web_search; required search or search history cannot be omitted",
    )
    .with_code("unsupported_web_search")
}

pub(super) fn validate(body: &Value) -> Result<(), GatewayError> {
    let choice = &body["tool_choice"];
    if search(choice)
        || (choice["type"] == "allowed_tools"
            && choice["tools"]
                .as_array()
                .is_some_and(|v| v.iter().any(search)))
        || body["input"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["type"] == "web_search_call"))
    {
        return Err(unsupported());
    }

    let Some(tools) = body["tools"].as_array() else {
        return Ok(());
    };
    // "required" demands at least one callable tool, not necessarily search.
    if choice == "required"
        && tools.iter().any(search)
        && !tools.iter().any(|t| {
            t["type"]
                .as_str()
                .is_some_and(|kind| !kind.is_empty() && kind != "web_search")
        })
    {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn adapt_search(body: &mut Value) -> Result<(), GatewayError> {
    validate(body)?;
    let Some(tools) = body.get_mut("tools").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    let count = tools.len();
    tools.retain(|t| !search(t));
    if tools.len() == count {
        return Ok(());
    }
    // Sources are conditional output for a search call, not a request to execute one.
    let empty_include = body
        .get_mut("include")
        .and_then(Value::as_array_mut)
        .is_some_and(|include| {
            let before = include.len();
            include.retain(|field| field != "web_search_call.action.sources");
            before > 0 && include.is_empty()
        });
    if empty_include {
        if let Some(map) = body.as_object_mut() {
            map.remove("include");
        }
    }
    tracing::warn!(
        code = "optional_web_search_omitted",
        "Omitted optional web_search after this upstream model rejected it"
    );
    Ok(())
}
