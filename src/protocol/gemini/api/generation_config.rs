//! Gemini `generationConfig` parameter mapping and foreign top-level extra filtering.

use serde_json::{json, Map, Value};

use crate::protocol::canonical::{CanonicalRelayRequest, EndpointKind, ProtocolFamily};

pub(super) fn apply_generation_and_extra_fields(req: &CanonicalRelayRequest, body: &mut Value) {
    let logprobs_enabled = req
        .extra
        .get("logprobs")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    for (key, value) in &req.extra {
        let _ =
            try_pack_generation_config_field(body, key, value, req.endpoint_kind, logprobs_enabled);
    }

    for cfg_key in ["generation_config", "generationConfig"] {
        if let Some(explicit_cfg) = req.extra.get(cfg_key).and_then(Value::as_object) {
            merge_explicit_generation_config(body, explicit_cfg);
        }
    }

    for (key, value) in &req.extra {
        if should_skip_top_level_extra(key, req.protocol_family, req.endpoint_kind) {
            continue;
        }
        body[key] = value.clone();
    }
}

fn generation_config_mut(body: &mut Value) -> Option<&mut Map<String, Value>> {
    body.as_object_mut()
        .map(|map| map.entry("generationConfig").or_insert_with(|| json!({})))
        .and_then(Value::as_object_mut)
}

fn merge_explicit_generation_config(body: &mut Value, explicit_cfg: &Map<String, Value>) {
    if explicit_cfg.is_empty() {
        return;
    }
    let Some(config) = generation_config_mut(body) else {
        return;
    };
    for (k, v) in explicit_cfg {
        if matches!(k.as_str(), "thinking_config" | "thinkingConfig") {
            if let Some(norm) = super::thinking::normalize_gemini_thinking_object(v) {
                config.insert("thinkingConfig".to_string(), norm);
            }
        } else {
            config.insert(k.clone(), v.clone());
        }
    }
}

fn is_generation_config_alias(normalized_key: &str, endpoint_kind: EndpointKind) -> bool {
    matches!(
        normalized_key,
        "temperature"
            | "top_p"
            | "topp"
            | "top_k"
            | "topk"
            | "max_tokens"
            | "max_completion_tokens"
            | "max_output_tokens"
            | "maxoutputtokens"
            | "stop"
            | "stop_sequences"
            | "stopsequences"
            | "n"
            | "candidate_count"
            | "candidatecount"
            | "presence_penalty"
            | "presencepenalty"
            | "frequency_penalty"
            | "frequencypenalty"
            | "seed"
            | "logprobs"
            | "top_logprobs"
            | "toplogprobs"
            | "response_format"
            | "generationconfig"
            | "generation_config"
    ) || (normalized_key == "text" && endpoint_kind == EndpointKind::Responses)
}

fn should_skip_top_level_extra(
    key: &str,
    protocol_family: ProtocolFamily,
    endpoint_kind: EndpointKind,
) -> bool {
    let trimmed = key.trim();
    let normalized = trimmed.to_ascii_lowercase();
    if trimmed.starts_with("gateway_")
        || trimmed.starts_with("neuro_")
        || matches!(normalized.as_str(), "model" | "stream")
        || is_generation_config_alias(&normalized, endpoint_kind)
        || super::thinking::is_handled_thinking_extra_key(&normalized)
    {
        return true;
    }
    if protocol_family == ProtocolFamily::GeminiGenerateContent {
        return false;
    }
    !matches!(
        trimmed,
        "contents"
            | "tools"
            | "toolConfig"
            | "tool_config"
            | "safetySettings"
            | "safety_settings"
            | "cachedContent"
            | "cached_content"
            | "systemInstruction"
            | "system_instruction"
            | "labels"
    )
}

fn try_pack_generation_config_field(
    body: &mut Value,
    key: &str,
    value: &Value,
    endpoint_kind: EndpointKind,
    logprobs_enabled: bool,
) -> bool {
    let normalized = key.trim().to_ascii_lowercase();
    if !is_generation_config_alias(&normalized, endpoint_kind)
        || matches!(
            normalized.as_str(),
            "generationconfig" | "generation_config"
        )
    {
        return false;
    }
    if value.is_null() {
        return true;
    }

    match normalized.as_str() {
        "temperature" => {
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert("temperature".to_string(), value.clone());
            }
            true
        }
        "top_p" | "topp" => {
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert("topP".to_string(), value.clone());
            }
            true
        }
        "top_k" | "topk" => {
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert("topK".to_string(), value.clone());
            }
            true
        }
        "max_tokens" | "max_completion_tokens" | "max_output_tokens" | "maxoutputtokens" => {
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert("maxOutputTokens".to_string(), value.clone());
            }
            true
        }
        "stop" | "stop_sequences" | "stopsequences" => {
            let stop_sequences = match value {
                Value::String(text) => json!([text]),
                Value::Array(items) => Value::Array(items.clone()),
                _ => value.clone(),
            };
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert("stopSequences".to_string(), stop_sequences);
            }
            true
        }
        "n" | "candidate_count" | "candidatecount" => {
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert("candidateCount".to_string(), value.clone());
            }
            true
        }
        "presence_penalty" | "presencepenalty" => {
            if value.is_number() {
                if let Some(cfg) = generation_config_mut(body) {
                    cfg.insert("presencePenalty".to_string(), value.clone());
                }
            }
            true
        }
        "frequency_penalty" | "frequencypenalty" => {
            if value.is_number() {
                if let Some(cfg) = generation_config_mut(body) {
                    cfg.insert("frequencyPenalty".to_string(), value.clone());
                }
            }
            true
        }
        "seed" => {
            if value.is_i64() || value.is_u64() {
                if let Some(cfg) = generation_config_mut(body) {
                    cfg.insert("seed".to_string(), value.clone());
                }
            }
            true
        }
        "logprobs" => {
            if let Some(flag) = value.as_bool() {
                if let Some(cfg) = generation_config_mut(body) {
                    cfg.insert("responseLogprobs".to_string(), Value::Bool(flag));
                }
            }
            true
        }
        "top_logprobs" | "toplogprobs" => {
            if logprobs_enabled && (value.is_i64() || value.is_u64()) {
                if let Some(cfg) = generation_config_mut(body) {
                    cfg.insert("logprobs".to_string(), value.clone());
                }
            }
            true
        }
        "response_format" => {
            apply_structured_output_format(body, value);
            true
        }
        "text" if endpoint_kind == EndpointKind::Responses => {
            if let Some(fmt) = value.get("format") {
                apply_structured_output_format(body, fmt);
            }
            true
        }
        _ => false,
    }
}

fn apply_structured_output_format(body: &mut Value, format_val: &Value) {
    let Some(obj) = format_val.as_object() else {
        return;
    };
    let Some(kind) = obj.get("type").and_then(Value::as_str) else {
        return;
    };
    match kind {
        "json_object" => {
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert(
                    "responseMimeType".to_string(),
                    Value::String("application/json".to_string()),
                );
            }
        }
        "json_schema" => {
            let schema = obj
                .get("json_schema")
                .and_then(|js| js.get("schema"))
                .or_else(|| obj.get("schema"))
                .filter(|s| s.is_object())
                .cloned();
            if let Some(cfg) = generation_config_mut(body) {
                cfg.insert(
                    "responseMimeType".to_string(),
                    Value::String("application/json".to_string()),
                );
                if let Some(schema_obj) = schema {
                    cfg.insert("responseJsonSchema".to_string(), schema_obj);
                }
            }
        }
        _ => {}
    }
}
