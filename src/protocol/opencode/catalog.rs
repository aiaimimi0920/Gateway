//! OpenCode Console & Go `/models` catalog filtering and free-tier client restriction checks.
use super::*;
use serde_json::Value;

/// OpenCode Console (`opencode-api`) restricts zero-cost chat models (`big-pickle` and `*-free`
/// chat models) to the official OpenCode client (`HTTP 403` for external harnesses).
/// OpenCode Go (`opencode-go-api`) explicitly permits Go's included `-free` fallback models.
pub fn metered_free_chat_restricted(model: &str) -> bool {
    let lower = model.trim().to_ascii_lowercase();
    let bare = lower.strip_prefix("opencode/").unwrap_or(&lower);
    if bare == "big-pickle" {
        return true;
    }
    bare.ends_with("-free") && !bare.starts_with("jev-")
}

pub(crate) fn ensure_model_callable(product: Product, model: &str) -> Result<(), GatewayError> {
    let trimmed = model.trim();
    if trimmed.is_empty() {
        return Err(invalid());
    }
    if product == Product::Metered && metered_free_chat_restricted(trimmed) {
        return Err(abort_bad_request(
            "opencode_free_tier_client_restricted",
            "OpenCode free-tier chat models are only served through the anonymous opencode-free-api lane; use a paid Console model, opencode-go-api, or opencode-free-api.",
        ));
    }
    if product == Product::Free && !metered_free_chat_restricted(trimmed) {
        return Err(abort_bad_request(
            "opencode_anonymous_paid_model",
            "opencode-free-api only serves OpenCode's official anonymous models (e.g. *-free, big-pickle); use a Console/Go preset for paid models.",
        ));
    }
    Ok(())
}

pub fn callable_model_for_preset(preset: Option<&str>, model: &str) -> bool {
    let Some(prod) = product_for_preset(preset) else {
        return true;
    };
    ensure_model_callable(prod, model).is_ok()
}

pub(crate) fn catalog_accepts_item(product: Product, item: &Value) -> bool {
    let Some(id) = item["id"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    // When models.dev metadata is present, keep only chat and embedding models (exclude image,
    // video, realtime, transcription, and decision-only entries). When absent, fall back to chat.
    if let Some(kind) = item.get("type").and_then(Value::as_str) {
        if !matches!(kind, "chat" | "embedding") {
            return false;
        }
    }
    if product == Product::Free {
        // 匿名通道只列官方免费模型；付费模型必须走 Console/Go。
        return metered_free_chat_restricted(id);
    }
    if product == Product::Metered {
        if metered_free_chat_restricted(id) {
            return false;
        }
        let is_chat = item.get("type").and_then(Value::as_str).unwrap_or("chat") == "chat";
        let zero_priced = item
            .pointer("/cost/text/input/price")
            .and_then(Value::as_f64)
            .zip(
                item.pointer("/cost/text/output/price")
                    .and_then(Value::as_f64),
            )
            .is_some_and(|(inp, out)| inp == 0.0 && out == 0.0);
        if is_chat && zero_priced {
            return false;
        }
    }
    true
}
