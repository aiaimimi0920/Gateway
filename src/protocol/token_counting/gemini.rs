//! Gemini native `:countTokens` request normalization, MLDev / Vertex wire packing,
//! and strict response validation.

use rquest::Method;
use serde_json::{json, Map, Value};

use crate::error::GatewayError;
use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind, ProtocolFamily};
use crate::routing::candidate::{ProviderAccountPayload, ProviderExecutionMode};
use crate::upstream::common::RequestPlan;

const CONTEXT_FIELDS: &[&str] = &[
    "systemInstruction",
    "system_instruction",
    "tools",
    "toolConfig",
    "tool_config",
    "generationConfig",
    "generation_config",
    "cachedContent",
    "cached_content",
    "safetySettings",
    "safety_settings",
];

pub fn supports_candidate(payload: &ProviderAccountPayload) -> bool {
    let Ok(flow) = crate::protocol::call_flow::prepare(payload) else {
        return false;
    };
    let resolved = flow.payload.as_ref();
    if !matches!(
        flow.call_adapter,
        "gemini_api_compatible" | "gemini_api_modular_compatible"
    ) {
        return false;
    }
    if flow.executor != "direct_http" {
        return false;
    }
    if resolved.resolve_execution_mode(EndpointKind::ChatCompletions)
        != ProviderExecutionMode::DirectHttp
    {
        return false;
    }
    if crate::protocol::dim_oauth::business::owns_payload(resolved) {
        return false;
    }
    if crate::protocol::vertex_express::owns_payload(resolved) {
        return crate::protocol::vertex_express::validate(resolved, resolved.canonical_adapter())
            .is_ok();
    }
    if crate::protocol::vertex_oauth::business::owns_payload(resolved) {
        return crate::protocol::vertex_oauth::business::validate(
            resolved,
            resolved.canonical_adapter(),
        )
        .is_ok();
    }
    !resolved.base_url.trim().is_empty()
}

pub fn normalize_count_tokens(
    body: Value,
    path_model: String,
) -> Result<CanonicalRelayRequest, GatewayError> {
    let model = path_model
        .trim()
        .strip_prefix("models/")
        .unwrap_or(path_model.trim())
        .to_string();
    if model.is_empty() {
        return Err(GatewayError::bad_request(
            "Gemini model path is missing the model name",
        ));
    }
    let Some(top) = body.as_object() else {
        return Err(GatewayError::bad_request(
            "Gemini countTokens body must be a JSON object",
        ));
    };
    if top.contains_key("stream") {
        return Err(GatewayError::bad_request(
            "Gemini countTokens does not accept `stream`",
        ));
    }

    let wrapped = top
        .get("generateContentRequest")
        .or_else(|| top.get("generate_content_request"));
    let source_obj = if let Some(inner) = wrapped {
        let Some(inner_map) = inner.as_object() else {
            return Err(GatewayError::bad_request(
                "`generateContentRequest` must be a JSON object",
            ));
        };
        if top.get("contents").is_some() || CONTEXT_FIELDS.iter().any(|k| top.contains_key(*k)) {
            return Err(GatewayError::bad_request(
                "Cannot specify top-level `contents` or generation fields alongside `generateContentRequest`",
            ));
        }
        if inner_map.contains_key("stream") {
            return Err(GatewayError::bad_request(
                "Gemini countTokens does not accept `stream`",
            ));
        }
        inner_map
    } else {
        top
    };

    if !source_obj.get("contents").is_some_and(Value::is_array) {
        return Err(GatewayError::bad_request(
            "missing or invalid `contents` array",
        ));
    }

    let mut normalized_source = Value::Object(source_obj.clone());
    if let Some(obj) = normalized_source.as_object_mut() {
        if let Some(sys) = obj.get("systemInstruction").cloned() {
            obj.entry("system_instruction".to_string()).or_insert(sys);
        }
        if let Some(tc) = obj.get("tool_config").cloned() {
            obj.entry("toolConfig".to_string()).or_insert(tc);
        }
    }

    let mut canonical = crate::protocol::gemini_api::normalize_generate_content(
        normalized_source,
        Some(model),
        false,
    )?;
    canonical.protocol_family = ProtocolFamily::GeminiGenerateContent;
    canonical.endpoint_kind = EndpointKind::ChatCompletions;
    canonical.stream = false;
    canonical.raw_body = body;
    Ok(canonical)
}

pub fn build_upstream_plan(
    payload: &ProviderAccountPayload,
    raw_body: &Value,
    upstream_model: &str,
) -> Result<RequestPlan, GatewayError> {
    let flow = crate::protocol::call_flow::prepare(payload)?;
    let payload = flow.payload.as_ref();
    if !supports_candidate(payload) {
        return Err(GatewayError::bad_request(
            "Selected upstream does not support native Gemini countTokens",
        )
        .with_code("token_counting_not_supported"));
    }
    let clean_model = upstream_model
        .trim()
        .strip_prefix("models/")
        .unwrap_or(upstream_model.trim());
    if clean_model.is_empty() {
        return Err(GatewayError::bad_request(
            "Upstream Gemini model identifier cannot be empty",
        ));
    }
    let top = raw_body.as_object().ok_or_else(|| {
        GatewayError::bad_request("Gemini countTokens body must be a JSON object")
    })?;
    let wrapped = top
        .get("generateContentRequest")
        .or_else(|| top.get("generate_content_request"))
        .and_then(Value::as_object);
    let source = wrapped.unwrap_or(top);

    let is_vertex = crate::protocol::vertex_express::owns_payload(payload)
        || crate::protocol::vertex_oauth::business::owns_payload(payload);
    let wire_body = if is_vertex {
        build_vertex_count_tokens_body(source)
    } else {
        build_mldev_count_tokens_body(source, wrapped.is_some(), clean_model)
    };

    let path = resolve_count_tokens_path(payload, clean_model, is_vertex);
    let plan = RequestPlan {
        method: Method::POST,
        url: format!("{}{}", payload.base_url.trim_end_matches('/'), path),
        query: Vec::new(),
        body: Some(wire_body),
        response_kind: EndpointKind::ChatCompletions,
    };
    crate::protocol::vertex_express::validate_plan(payload, &plan)?;
    crate::protocol::vertex_oauth::business::validate_plan(payload, &plan)?;
    Ok(plan)
}

fn resolve_count_tokens_path(
    payload: &ProviderAccountPayload,
    model: &str,
    is_vertex: bool,
) -> String {
    if !is_vertex {
        if let Some(custom) = payload
            .chat_completions_path
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let replaced = custom.replace("{model}", model);
            if let Some(prefix) = replaced.strip_suffix(":generateContent") {
                return format!("{prefix}:countTokens");
            }
            if let Some(prefix) = replaced.strip_suffix(":streamGenerateContent") {
                return format!("{prefix}:countTokens");
            }
        }
    }
    format!("/models/{model}:countTokens")
}

fn build_mldev_count_tokens_body(
    source: &Map<String, Value>,
    had_wrapper: bool,
    upstream_model: &str,
) -> Value {
    let has_extra_context = CONTEXT_FIELDS.iter().any(|key| source.contains_key(*key));
    if !had_wrapper && !has_extra_context {
        return json!({
            "contents": source.get("contents").cloned().unwrap_or_else(|| json!([])),
        });
    }
    let mut inner = source.clone();
    inner.remove("stream");
    inner.insert(
        "model".to_string(),
        Value::String(format!("models/{upstream_model}")),
    );
    json!({
        "generateContentRequest": Value::Object(inner),
    })
}

fn build_vertex_count_tokens_body(source: &Map<String, Value>) -> Value {
    let mut out = Map::new();
    if let Some(contents) = source.get("contents") {
        out.insert("contents".to_string(), contents.clone());
    }
    if let Some(sys) = source
        .get("systemInstruction")
        .or_else(|| source.get("system_instruction"))
    {
        out.insert("systemInstruction".to_string(), sys.clone());
    }
    if let Some(tools) = source.get("tools") {
        out.insert("tools".to_string(), tools.clone());
    }
    if let Some(tool_cfg) = source
        .get("toolConfig")
        .or_else(|| source.get("tool_config"))
    {
        out.insert("toolConfig".to_string(), tool_cfg.clone());
    }
    if let Some(gen_cfg) = source
        .get("generationConfig")
        .or_else(|| source.get("generation_config"))
    {
        out.insert("generationConfig".to_string(), gen_cfg.clone());
    }
    if let Some(cached) = source
        .get("cachedContent")
        .or_else(|| source.get("cached_content"))
    {
        out.insert("cachedContent".to_string(), cached.clone());
    }
    Value::Object(out)
}

pub fn validate_response(body: Value) -> Result<Value, GatewayError> {
    let Some(obj) = body.as_object() else {
        return Err(GatewayError::server_error(
            "Upstream Gemini countTokens response is not a JSON object",
        )
        .with_code("invalid_count_tokens_response"));
    };
    if obj.contains_key("candidates") || obj.get("totalTokens").and_then(Value::as_u64).is_none() {
        return Err(GatewayError::server_error(
            "Upstream Gemini countTokens response is missing numeric `totalTokens`",
        )
        .with_code("invalid_count_tokens_response"));
    }
    Ok(body)
}
