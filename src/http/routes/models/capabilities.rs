//! Model-level hints, not promises about every relay or subsequent fallback.
use super::*;
use crate::protocol::chatgpt::codex_client::catalog::capabilities::{
    Capabilities, Details, Effort,
};

impl PublicModel {
    pub(super) fn project(info: ModelInfo, rows: &[&Capabilities]) -> Self {
        let builtin = ReasoningMetadata::for_model(&info.id);
        if matches!(builtin, Some(ReasoningMetadata::Native { .. })) {
            return Self {
                info,
                reasoning: builtin,
                details: Details::default(),
                modes: Default::default(),
            };
        }
        let mut details = merge_details(rows);
        if details.input_modalities.is_none()
            && matches!(
                info.id.as_str(),
                "gpt-6.3-astra" | "gpt-6.1-sol" | "gpt-6-astra" | "gpt-6.2-sol" | "gpt-6.2-astra"
            )
        {
            details.input_modalities = Some(vec!["text".into(), "image".into()]);
        }
        if !details
            .input_modalities
            .as_ref()
            .is_some_and(|m| m.iter().any(|v| v == "image"))
        {
            details.supports_image_detail_original = None;
        }
        let mut reasoning = merge_reasoning(rows, builtin);
        if reasoning.is_none()
            && rows.iter().any(|r| r.efforts.is_some())
            && info.id == crate::protocol::chatgpt::codex_client::catalog::capabilities::ASTRA
        {
            // Distinguish an explicit denial from a missing hint in client caches.
            reasoning = Some(ReasoningMetadata::OpenAi {
                default_reasoning_level: None,
                supported_reasoning_levels: vec![],
            });
        }
        Self {
            info,
            reasoning,
            modes: codex::Modes::from_rows(rows),
            details,
        }
    }
}

// Intersect explicit declarations only. Missing fields are unknown, not false.
fn intersection<T: Clone + PartialEq>(mut sets: impl Iterator<Item = Vec<T>>) -> Option<Vec<T>> {
    let mut common = sets.next()?;
    for set in sets {
        common.retain(|item| set.contains(item));
    }
    Some(common)
}

fn consensus<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

fn merge_details(rows: &[&Capabilities]) -> Details {
    let details = rows.iter().map(|c| &c.details);
    let mut merged = Details {
        input_modalities: intersection(details.clone().filter_map(|d| d.input_modalities.clone())),
        context_window: details.clone().filter_map(|d| d.context_window).min(),
        max_context_window: details.clone().filter_map(|d| d.max_context_window).min(),
        max_output_tokens: details.clone().filter_map(|d| d.max_output_tokens).min(),
        supports_parallel_tool_calls: details
            .clone()
            .filter_map(|d| d.supports_parallel_tool_calls)
            .min(),
        supports_image_detail_original: details
            .clone()
            .filter_map(|d| d.supports_image_detail_original)
            .min(),
        support_verbosity: details.clone().filter_map(|d| d.support_verbosity).min(),
        supports_reasoning_summaries: details
            .clone()
            .filter_map(|d| d.supports_reasoning_summaries)
            .min(),
        default_reasoning_summary: consensus(
            details.clone().filter_map(|d| d.default_reasoning_summary),
        ),
        default_verbosity: consensus(details.clone().filter_map(|d| d.default_verbosity)),
        effective_context_window_percent: details
            .clone()
            .filter_map(|d| d.effective_context_window_percent)
            .min(),
        auto_compact_token_limit: details
            .clone()
            .filter_map(|d| d.auto_compact_token_limit)
            .min(),
        prefer_websockets: details.filter_map(|d| d.prefer_websockets).min(),
    };
    if merged
        .context_window
        .zip(merged.max_context_window)
        .is_some_and(|(n, max)| n > max)
    {
        merged.context_window = None;
    }
    if merged
        .max_output_tokens
        .zip(merged.max_context_window.or(merged.context_window))
        .is_some_and(|(n, max)| n > max)
    {
        merged.max_output_tokens = None;
    }
    merged.discard_conflicts();
    merged
}

fn merge_reasoning(
    rows: &[&Capabilities],
    builtin: Option<ReasoningMetadata>,
) -> Option<ReasoningMetadata> {
    if rows.is_empty() {
        return builtin;
    }
    let (fallback, levels) = match builtin {
        Some(ReasoningMetadata::OpenAi {
            default_reasoning_level,
            supported_reasoning_levels,
        }) => (default_reasoning_level, supported_reasoning_levels),
        _ => (None, Vec::new()),
    };
    let levels = match intersection(rows.iter().filter_map(|c| c.efforts.clone())) {
        Some(efforts) => efforts.into_iter().map(level).collect(),
        None => levels,
    };
    // An explicit empty set or disjoint declarations suppress the static list.
    if levels.is_empty() {
        return None;
    }
    let mut defaults = rows.iter().filter_map(|c| c.default_effort);
    let default = match defaults.next() {
        Some(first) => defaults.all(|v| v == first).then(|| level(first).effort),
        None => fallback,
    };
    Some(ReasoningMetadata::OpenAi {
        default_reasoning_level: default
            .filter(|v| *v != "persistent" && levels.iter().any(|l| l.effort == *v)),
        supported_reasoning_levels: levels,
    })
}

// Never publish free-form native descriptions, which may contain private data.
fn level(effort: Effort) -> ReasoningLevel {
    match effort {
        Effort::None => GPT_5_REASONING_LEVELS[0],
        Effort::Minimal => ReasoningLevel {
            effort: "minimal",
            description: "Minimal reasoning",
        },
        Effort::Low => LOW,
        Effort::Medium => MEDIUM,
        Effort::High => HIGH,
        Effort::Xhigh => XHIGH,
        Effort::Max => GPT_6_REASONING_LEVELS[4],
        Effort::Ultra => ReasoningLevel {
            effort: "ultra",
            description: "Ultra reasoning effort",
        },
        Effort::Persistent => ReasoningLevel {
            effort: "persistent",
            description: "Keep working on long-running tasks",
        },
    }
}

#[test]
fn codex_catalog_conflicts_do_not_union_or_reinstate_builtin_capabilities() {
    use serde_json::json;
    let project = |values: &[&Capabilities]| {
        serde_json::to_value(PublicModel::project(
            ModelInfo {
                id: "gpt-6.2-sol".into(),
                object: "model".into(),
                created: 0,
                owned_by: "fixture".into(),
            },
            values,
        ))
        .unwrap()
    };
    let image = serde_json::from_value(json!({"details":{"input_modalities":["text","image"],
        "context_window":64000,"supports_parallel_tool_calls":true},"efforts":["low","high"],"default_effort":"low"})).unwrap();
    let text = serde_json::from_value(json!({"details":{"input_modalities":["text"],
        "context_window":32000,"supports_parallel_tool_calls":false},"efforts":["high"],"default_effort":"high"})).unwrap();
    for merged in [project(&[&image, &text]), project(&[&text, &image])] {
        assert_eq!(merged["input_modalities"], json!(["text"]));
        assert_eq!(merged["context_window"], 32000);
        assert_eq!(merged["supports_parallel_tool_calls"], false);
        assert_eq!(
            merged["supported_reasoning_levels"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(merged["supported_reasoning_levels"][0]["effort"], "high");
        assert!(merged.get("default_reasoning_level").is_none());
    }
    let empty = Capabilities {
        efforts: Some(vec![]),
        ..Default::default()
    };
    let merged = project(&[&empty]);
    assert!(merged.get("supported_reasoning_levels").is_none());
    assert!(merged.get("default_reasoning_level").is_none());
}
