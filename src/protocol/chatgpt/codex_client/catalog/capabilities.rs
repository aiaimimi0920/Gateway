//! Credential-owned projection, never a source of model IDs for routing.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

mod modes;
pub(crate) use modes::{version, ASTRA, PUBLIC_ULTRAFAST};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    account_digest: String,
    pub(crate) models: BTreeMap<String, Capabilities>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Effort {
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
    Ultra,
    Persistent,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capabilities {
    pub details: Details,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub efforts: Option<Vec<Effort>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<Effort>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fast: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ultrafast: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimal_client_version: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Details {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_modalities: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_context_window: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_parallel_tool_calls: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_image_detail_original: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support_verbosity: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_reasoning_summaries: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_reasoning_summary: Option<Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_verbosity: Option<Verbosity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_context_window_percent: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_compact_token_limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefer_websockets: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Summary {
    Auto,
    Concise,
    Detailed,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Verbosity {
    Low,
    Medium,
    High,
}

impl Details {
    pub(crate) fn discard_conflicts(&mut self) {
        if self.support_verbosity == Some(false) {
            self.default_verbosity = None;
        }
        if self.supports_reasoning_summaries == Some(false) {
            self.default_reasoning_summary = None;
        }
        if self
            .auto_compact_token_limit
            .zip(self.context_window.or(self.max_context_window))
            .is_some_and(|(n, max)| n > max)
        {
            self.auto_compact_token_limit = None;
        }
    }
}

impl Snapshot {
    pub(super) fn new(account: &str, models: BTreeMap<String, Capabilities>) -> Self {
        Self {
            account_digest: hex::encode(Sha256::digest(account)),
            models,
        }
    }

    // Check once when indexing each immutable snapshot, including after account edits.
    pub(crate) fn matches(
        &self,
        preset: Option<&str>,
        payload: &crate::routing::candidate::ProviderAccountPayload,
    ) -> bool {
        let mut accounts = payload
            .headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("Chatgpt-Account-Id"));
        let Some((_, account)) = accounts.next() else {
            return false;
        };
        matches!(preset, Some("chatgpt-codex-oauth-official-api" | "codex"))
            && payload.base_url.trim_end_matches('/') == super::super::BASE_URL
            && accounts.next().is_none()
            && !account.is_empty()
            && self.account_digest == hex::encode(Sha256::digest(account))
            && self.models.len() <= 2048
            && self
                .models
                .iter()
                .all(|(slug, caps)| super::super::valid_slug(slug) && caps.valid())
    }
}

fn unique<T: PartialEq>(values: &[T], limit: usize) -> bool {
    values.len() <= limit
        && values
            .iter()
            .enumerate()
            .all(|(i, v)| !values[..i].contains(v))
}

fn modalities_valid(values: &[String]) -> bool {
    unique(values, 2)
        && values.iter().any(|v| v == "text")
        && values
            .iter()
            .all(|v| matches!(v.as_str(), "text" | "image"))
}

const MAX_TOKENS: u32 = 100_000_000;

impl Capabilities {
    fn valid(&self) -> bool {
        let d = &self.details;
        d.input_modalities
            .as_ref()
            .is_none_or(|v| modalities_valid(v))
            && self.efforts.as_ref().is_none_or(|v| unique(v, 9))
            && self
                .minimal_client_version
                .as_deref()
                .is_none_or(|v| version(v).is_some())
            && d.effective_context_window_percent
                .is_none_or(|n| (1..=100).contains(&n))
            && d.auto_compact_token_limit
                .zip(d.context_window.or(d.max_context_window))
                .is_none_or(|(n, max)| n <= max)
            && [
                d.context_window,
                d.max_context_window,
                d.max_output_tokens,
                d.auto_compact_token_limit,
            ]
            .into_iter()
            .flatten()
            .all(|n| (1..=MAX_TOKENS).contains(&n))
            && d.context_window
                .zip(d.max_context_window)
                .is_none_or(|(n, max)| n <= max)
            && d.max_output_tokens
                .zip(d.max_context_window.or(d.context_window))
                .is_none_or(|(n, max)| n <= max)
    }

    pub(super) fn project(entry: &Value) -> Option<Self> {
        if entry["visibility"] != "list"
            || !matches!(
                entry.get("supported_in_api"),
                None | Some(Value::Bool(true))
            )
        {
            // Keep negative evidence for pinned models: a missing row would
            // otherwise become a positive declaration on the next refresh.
            return (entry["slug"] == ASTRA).then(|| Self {
                efforts: Some(vec![]),
                fast: Some(false),
                ..Self::default()
            });
        }
        let tokens = |key: &str| {
            u32::try_from(entry[key].as_u64()?)
                .ok()
                .filter(|n| (1..=MAX_TOKENS).contains(n))
        };
        let mut details = Details {
            input_modalities: entry["input_modalities"]
                .as_array()
                .filter(|a| a.len() <= 4 && unique(a, 4))
                .and_then(|a| {
                    a.iter()
                        // Preserve explicit text-only (no image) evidence even if
                        // a future catalog also lists audio/video we cannot promise.
                        .filter(|v| !matches!(v.as_str(), Some("audio" | "video")))
                        .map(|v| v.as_str().filter(|s| s.len() <= 5).map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                })
                .filter(|a| modalities_valid(a)),
            context_window: tokens("context_window"),
            max_context_window: tokens("max_context_window"),
            max_output_tokens: tokens("max_output_tokens"),
            supports_parallel_tool_calls: entry["supports_parallel_tool_calls"].as_bool(),
            supports_image_detail_original: entry["supports_image_detail_original"].as_bool(),
            support_verbosity: entry["support_verbosity"].as_bool(),
            supports_reasoning_summaries: entry["supports_reasoning_summaries"].as_bool(),
            default_reasoning_summary: Summary::deserialize(&entry["default_reasoning_summary"])
                .ok(),
            default_verbosity: Verbosity::deserialize(&entry["default_verbosity"]).ok(),
            effective_context_window_percent: entry["effective_context_window_percent"]
                .as_u64()
                .filter(|n| (1..=100).contains(n))
                .map(|n| n as u8),
            auto_compact_token_limit: tokens("auto_compact_token_limit"),
            prefer_websockets: entry["prefer_websockets"].as_bool(),
        };
        if matches!((details.context_window, details.max_context_window), (Some(n), Some(max)) if n > max)
        {
            details.context_window = None;
            details.max_context_window = None;
        }
        if matches!((details.max_output_tokens, details.max_context_window.or(details.context_window)), (Some(n), Some(max)) if n > max)
        {
            details.max_output_tokens = None;
        }
        details.discard_conflicts();
        let effort = |v: &Value| {
            v.as_str()
                .filter(|s| s.len() <= 10)
                .and_then(|_| Effort::deserialize(v).ok())
        };
        let efforts = entry.get("supported_reasoning_levels").map(|levels| {
            levels
                .as_array()
                .filter(|a| a.len() <= 9)
                .and_then(|a| {
                    a.iter()
                        .map(|v| effort(&v["effort"]))
                        .collect::<Option<Vec<_>>>()
                })
                .filter(|v| unique(v, 9))
                .unwrap_or_default()
        });
        let default_effort = effort(&entry["default_reasoning_level"]);
        let caps = Self {
            details,
            efforts,
            default_effort,
            fast: modes::tier(entry, "fast"),
            ultrafast: modes::tier(entry, "ultrafast"),
            minimal_client_version: entry["minimal_client_version"]
                .as_str()
                .filter(|v| version(v).is_some())
                .map(str::to_owned),
        };
        (caps != Self::default()).then_some(caps)
    }
}
