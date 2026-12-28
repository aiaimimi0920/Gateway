//! Opt-in Codex ModelsResponse alongside the ordinary authenticated OpenAI list.
use super::*;
use crate::protocol::chatgpt::codex_client::catalog::capabilities::{version, Capabilities, ASTRA};
use serde_json::{json, Value};

#[cfg(test)]
mod tests;

#[derive(Default, Serialize)]
pub(super) struct Modes {
    #[serde(skip_serializing_if = "Option::is_none")]
    supports_desktop_persistent: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    additional_speed_tiers: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    service_tiers: Option<Vec<ServiceTier>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    minimal_client_version: Option<String>,
}

#[derive(Serialize)]
struct ServiceTier {
    id: &'static str,
    name: &'static str,
    description: &'static str,
}

const FAST: ServiceTier = ServiceTier {
    id: "priority",
    name: "Fast",
    description: "2x speed, increased usage",
};
const ULTRAFAST: ServiceTier = ServiceTier {
    id: "ultrafast",
    name: "Ultrafast",
    description: "Highest speed, increased usage",
};

impl Modes {
    pub(super) fn from_rows(rows: &[&Capabilities]) -> Self {
        let fast = rows.iter().filter_map(|c| c.fast).min();
        let ultrafast = rows.iter().filter_map(|c| c.ultrafast).min();
        let tiers = fast.or(ultrafast).map(|_| {
            let mut tiers = Vec::new();
            if fast == Some(true) {
                tiers.push(FAST);
            }
            if ultrafast == Some(true) {
                tiers.push(ULTRAFAST);
            }
            tiers
        });
        Self {
            supports_desktop_persistent: None,
            additional_speed_tiers: tiers.as_ref().map(|v| {
                v.iter()
                    .map(|t| if t.id == "priority" { "fast" } else { t.id })
                    .collect()
            }),
            service_tiers: tiers,
            minimal_client_version: rows
                .iter()
                .filter_map(|c| c.minimal_client_version.as_ref())
                .max_by_key(|v| version(v))
                .cloned(),
        }
    }
}

impl PublicModel {
    pub(super) fn hosted(
        info: ModelInfo,
        hosted: &HostedAstra,
        groups: Option<&RouteAccountGroupConstraint>,
    ) -> Self {
        let rows = hosted.rows(&info.id, groups);
        Self::declared(info, rows)
    }

    pub(super) fn declared(info: ModelInfo, (rows, desktop): (Vec<&Capabilities>, bool)) -> Self {
        let mut model = Self::project(info, &rows);
        if desktop && rows.is_empty() {
            // The loop is client-driven; do not imply server-side reasoning or a paid tier.
            model.modes.supports_desktop_persistent = Some(true);
            model.modes.additional_speed_tiers = Some(vec![]);
            model.modes.service_tiers = Some(vec![]);
        }
        model
    }
}

// codex-api/src/endpoint/models.rs appends client_version to model_catalog_url.
// The client version is a format signal only, never an entitlement or a default.
pub(super) fn requested(query: Option<&str>) -> bool {
    query.is_some_and(|q| {
        url::form_urlencoded::parse(q.as_bytes()).any(|(k, v)| {
            k == "client_version"
                && v.len() <= 64
                && version(v.split(['-', '+']).next().unwrap_or_default()).is_some()
        })
    })
}

pub(super) fn row(model: &PublicModel) -> Value {
    // The native decoder requires a template; never copy account-owned prompts or
    // arbitrary upstream instructions. Existing model_catalog_json is untouched.
    let mut row = json!({
        "slug": model.info.id, "display_name": model.info.id,
        "shell_type":"unified_exec", "visibility":"list", "supported_in_api":true, "priority":10000,
        "support_verbosity":false, "supported_reasoning_levels":[], "input_modalities":["text"],
        "truncation_policy":{"mode":"tokens","limit":10000}, "experimental_supported_tools":[],
        "model_messages":{"instructions_template":"You are a coding assistant. Follow the user instructions and use the available tools when needed."}
    });
    let target = row.as_object_mut().expect("Codex model object");
    for fields in [
        json!(model.details),
        json!(model.modes),
        json!(model.reasoning),
    ] {
        if let Value::Object(map) = fields {
            target.extend(map);
        }
    }
    // This is the client's root-turn clock, not an HTTP timeout or an upstream
    // entitlement. Use only the visible intersection, never account-supplied text.
    if model.info.id == ASTRA
        && matches!(
            &model.reasoning,
            Some(ReasoningMetadata::OpenAi { supported_reasoning_levels, .. })
                if supported_reasoning_levels.iter().any(|level| level.effort == "persistent")
        )
    {
        row["model_messages"]["persistent_turn_budget"] = json!({
            "budget_seconds": 86_400,
            "instructions": concat!(
                "You have up to 24 hours for this turn. Keep working while there are useful steps ",
                "within the requested scope. Before finishing, check the remaining requirements ",
                "and verify the result. For time-bound tasks, use the clock and honor the requested ",
                "duration. Respect cancellation, authorization and the user's limits."
            ),
            "deadline_template": "Task deadline: {{ deadline }}."
        });
    }
    row
}
