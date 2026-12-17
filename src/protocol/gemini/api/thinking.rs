//! Cross-protocol reasoning / thinking translation into Gemini `generationConfig.thinkingConfig`.
//!
//! Translates OpenAI `reasoning_effort`, OpenAI Responses `reasoning.effort`,
//! Anthropic `thinking` / `output_config.effort`, and explicit Gemini `thinkingConfig`
//! (including `extra_body.google.thinking_config`) into `generationConfig.thinkingConfig`
//! using `thinkingBudget` for Gemini 2.5 models and `thinkingLevel` for Gemini 3+ / `-latest`
//! thinking text models, while omitting `thinkingConfig` on non-thinking / media models.

use serde_json::{json, Map, Value};

use crate::protocol::canonical::CanonicalRelayRequest;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GeminiThinkingMode {
    Unsupported,
    Budget25 { is_pro: bool },
    Level3 { is_pro: bool },
    Level4 { supports_xhigh: bool },
}

pub(super) fn is_handled_thinking_extra_key(key: &str) -> bool {
    matches!(
        key.trim().to_ascii_lowercase().as_str(),
        "reasoning_effort"
            | "reasoning"
            | "thinking"
            | "thinkingconfig"
            | "thinking_config"
            | "output_config"
            | "google"
    )
}

pub(super) fn apply_thinking_and_google_extensions(
    req: &CanonicalRelayRequest,
    model: &str,
    body: &mut Value,
) {
    apply_google_extra_body_top_level(req, body);
    apply_thinking(req, model, body);
    // This floating Flash alias rejects MINIMAL. Do not change pinned models or
    // Flash Lite: they have different capabilities. Keep other config fields.
    if model
        .trim()
        .trim_start_matches("models/")
        .eq_ignore_ascii_case("gemini-flash-latest")
    {
        if let Some(level) = body.pointer_mut("/generationConfig/thinkingConfig/thinkingLevel") {
            if level.as_str() == Some("MINIMAL") {
                *level = json!("LOW");
            }
        }
    }
}

fn apply_thinking(req: &CanonicalRelayRequest, model: &str, body: &mut Value) {
    if normalize_existing_generation_thinking_config(body) {
        return;
    }

    if let Some(explicit) = extract_explicit_gemini_thinking_config(req) {
        insert_thinking_config(body, explicit);
        return;
    }

    let mode = classify_gemini_thinking_model(model);
    if mode == GeminiThinkingMode::Unsupported {
        return;
    }

    if let Some(effort) = extract_cross_protocol_effort(req) {
        if let Some(mapped) = map_effort_to_thinking_config(effort, mode) {
            insert_thinking_config(body, mapped);
        }
        return;
    }

    if let Some(thinking_obj) = extract_anthropic_thinking_object(req) {
        if let Some(mapped) = map_anthropic_thinking_to_config(thinking_obj, mode) {
            insert_thinking_config(body, mapped);
        }
    }
}

fn apply_google_extra_body_top_level(req: &CanonicalRelayRequest, body: &mut Value) {
    let Some(google) = req.extra.get("google").and_then(Value::as_object) else {
        return;
    };
    let Some(top) = body.as_object_mut() else {
        return;
    };
    if !top.contains_key("cachedContent") && !top.contains_key("cached_content") {
        if let Some(cached) = google
            .get("cachedContent")
            .or_else(|| google.get("cached_content"))
            .filter(|v| !v.is_null())
        {
            top.insert("cachedContent".to_string(), cached.clone());
        }
    }
    if !top.contains_key("safetySettings") && !top.contains_key("safety_settings") {
        if let Some(safety) = google
            .get("safetySettings")
            .or_else(|| google.get("safety_settings"))
            .filter(|v| !v.is_null())
        {
            top.insert("safetySettings".to_string(), safety.clone());
        }
    }
}

fn normalize_existing_generation_thinking_config(body: &mut Value) -> bool {
    let Some(gen_cfg) = body
        .get_mut("generationConfig")
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    let raw = gen_cfg
        .remove("thinkingConfig")
        .or_else(|| gen_cfg.remove("thinking_config"));
    let Some(raw_val) = raw else {
        return false;
    };
    if let Some(normalized) = normalize_gemini_thinking_object(&raw_val) {
        gen_cfg.insert("thinkingConfig".to_string(), normalized);
        return true;
    }
    false
}

fn extract_explicit_gemini_thinking_config(req: &CanonicalRelayRequest) -> Option<Value> {
    let candidates = [
        req.extra.get("thinkingConfig"),
        req.extra.get("thinking_config"),
        req.extra
            .get("google")
            .and_then(|g| g.get("thinkingConfig").or_else(|| g.get("thinking_config"))),
        req.reasoning
            .as_ref()
            .filter(|val| looks_like_gemini_thinking_object(val)),
    ];
    candidates
        .into_iter()
        .flatten()
        .find_map(normalize_gemini_thinking_object)
}

fn looks_like_gemini_thinking_object(value: &Value) -> bool {
    value.as_object().is_some_and(|map| {
        map.keys().any(|k| {
            matches!(
                k.as_str(),
                "thinkingBudget"
                    | "thinking_budget"
                    | "thinkingLevel"
                    | "thinking_level"
                    | "includeThoughts"
                    | "include_thoughts"
            )
        })
    })
}

pub(super) fn normalize_gemini_thinking_object(value: &Value) -> Option<Value> {
    let map = value.as_object()?;
    let mut out = Map::new();
    for (k, v) in map {
        if v.is_null() {
            continue;
        }
        match k.as_str() {
            "thinkingBudget" | "thinking_budget" => {
                out.insert("thinkingBudget".to_string(), v.clone());
            }
            "thinkingLevel" | "thinking_level" => {
                let normalized = v
                    .as_str()
                    .map(|s| Value::String(s.trim().to_ascii_uppercase()))
                    .unwrap_or_else(|| v.clone());
                out.insert("thinkingLevel".to_string(), normalized);
            }
            "includeThoughts" | "include_thoughts" => {
                out.insert("includeThoughts".to_string(), v.clone());
            }
            other => {
                out.insert(other.to_string(), v.clone());
            }
        }
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

fn extract_cross_protocol_effort(req: &CanonicalRelayRequest) -> Option<&str> {
    if let Some(effort) = req.extra.get("reasoning_effort").and_then(Value::as_str) {
        return Some(effort);
    }
    if let Some(reasoning) = req.reasoning.as_ref() {
        if let Some(effort) = reasoning
            .as_str()
            .or_else(|| reasoning.get("effort").and_then(Value::as_str))
        {
            return Some(effort);
        }
    }
    req.extra
        .get("output_config")
        .and_then(|oc| oc.get("effort"))
        .and_then(Value::as_str)
}

fn extract_anthropic_thinking_object(req: &CanonicalRelayRequest) -> Option<&Map<String, Value>> {
    req.reasoning
        .as_ref()
        .and_then(Value::as_object)
        .filter(|m| m.contains_key("type") || m.contains_key("budget_tokens"))
        .or_else(|| req.extra.get("thinking").and_then(Value::as_object))
}

fn classify_gemini_thinking_model(model: &str) -> GeminiThinkingMode {
    let clean = model
        .trim()
        .strip_prefix("models/")
        .unwrap_or(model.trim())
        .to_ascii_lowercase();
    if clean.is_empty()
        || clean.starts_with("gemini-1.")
        || clean.starts_with("gemini-2.0")
        || [
            "image",
            "tts",
            "transcribe",
            "lyria",
            "nano-banana",
            "imagen",
            "veo",
            "embedding",
            "aqa",
            "robotics",
            "computer-use",
            "deep-research",
            "antigravity",
            "omni",
            "live",
            "audio",
        ]
        .iter()
        .any(|marker| clean.contains(marker))
    {
        return GeminiThinkingMode::Unsupported;
    }

    if clean.starts_with("gemini-2.5") {
        return GeminiThinkingMode::Budget25 {
            is_pro: clean.contains("pro"),
        };
    }
    if clean.starts_with("gemini-4") {
        return GeminiThinkingMode::Level4 {
            supports_xhigh: clean.contains("neon") || clean.contains("hydrogen"),
        };
    }
    if clean.starts_with("gemini-3")
        || matches!(
            clean.as_str(),
            "gemini-flash-latest" | "gemini-flash-lite-latest" | "gemini-pro-latest"
        )
        || clean.starts_with("gemini-flash-latest-")
        || clean.starts_with("gemini-flash-lite-latest-")
        || clean.starts_with("gemini-pro-latest-")
    {
        return GeminiThinkingMode::Level3 {
            is_pro: clean.contains("pro"),
        };
    }
    GeminiThinkingMode::Unsupported
}

fn map_effort_to_thinking_config(effort: &str, mode: GeminiThinkingMode) -> Option<Value> {
    let normalized = effort.trim().to_ascii_lowercase();
    if normalized.is_empty() || matches!(normalized.as_str(), "auto" | "default") {
        return None;
    }
    match mode {
        GeminiThinkingMode::Unsupported => None,
        GeminiThinkingMode::Budget25 { is_pro } => {
            let budget = match normalized.as_str() {
                "none" | "off" | "disabled" => {
                    if is_pro {
                        128
                    } else {
                        0
                    }
                }
                "minimal" | "low" => 1024,
                "medium" => 8192,
                "high" | "xhigh" | "max" => 24576,
                _ => return None,
            };
            Some(json!({ "thinkingBudget": budget }))
        }
        GeminiThinkingMode::Level3 { is_pro } => {
            let level = match normalized.as_str() {
                "none" | "off" | "disabled" | "minimal" => {
                    if is_pro {
                        "LOW"
                    } else {
                        "MINIMAL"
                    }
                }
                "low" => "LOW",
                "medium" => "MEDIUM",
                "high" | "xhigh" | "max" => "HIGH",
                _ => return None,
            };
            Some(json!({ "thinkingLevel": level }))
        }
        GeminiThinkingMode::Level4 { supports_xhigh } => {
            let level = match normalized.as_str() {
                "none" | "off" | "disabled" | "minimal" | "low" => "LOW",
                "medium" => "MEDIUM",
                "high" => "HIGH",
                "xhigh" | "max" => {
                    if supports_xhigh {
                        "XHIGH"
                    } else {
                        "HIGH"
                    }
                }
                _ => return None,
            };
            Some(json!({ "thinkingLevel": level }))
        }
    }
}

fn map_anthropic_thinking_to_config(
    thinking: &Map<String, Value>,
    mode: GeminiThinkingMode,
) -> Option<Value> {
    let kind = thinking
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("enabled")
        .trim()
        .to_ascii_lowercase();
    if kind == "adaptive" {
        return None;
    }
    if kind == "disabled" {
        return map_effort_to_thinking_config("none", mode);
    }
    if kind != "enabled" {
        return None;
    }
    let budget = thinking.get("budget_tokens").and_then(Value::as_u64)?;
    match mode {
        GeminiThinkingMode::Unsupported => None,
        GeminiThinkingMode::Budget25 { is_pro } => {
            let min_budget = if is_pro { 128 } else { 0 };
            Some(json!({ "thinkingBudget": budget.clamp(min_budget, 24576) }))
        }
        GeminiThinkingMode::Level3 { is_pro } => {
            let level = if budget <= 512 {
                if is_pro {
                    "LOW"
                } else {
                    "MINIMAL"
                }
            } else if budget <= 2048 {
                "LOW"
            } else if budget <= 12288 {
                "MEDIUM"
            } else {
                "HIGH"
            };
            Some(json!({ "thinkingLevel": level }))
        }
        GeminiThinkingMode::Level4 { .. } => {
            let level = if budget <= 2048 {
                "LOW"
            } else if budget <= 12288 {
                "MEDIUM"
            } else {
                "HIGH"
            };
            Some(json!({ "thinkingLevel": level }))
        }
    }
}

fn insert_thinking_config(body: &mut Value, thinking_config: Value) {
    if let Some(config) = body
        .as_object_mut()
        .map(|map| map.entry("generationConfig").or_insert_with(|| json!({})))
        .and_then(Value::as_object_mut)
    {
        config.insert("thinkingConfig".to_string(), thinking_config);
    }
}
