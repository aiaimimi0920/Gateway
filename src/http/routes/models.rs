// ---------------------------------------------------------------------------
// http/routes/models.rs — GET /v1/models
//
// Returns the list of models available through the gateway, compatible with
// the OpenAI /v1/models response format.
// ---------------------------------------------------------------------------

use std::sync::Arc;

use axum::{extract::State, http::HeaderMap, response::IntoResponse, Json};
use serde::Serialize;

use crate::http::extractors::OptionalBearerToken;
use crate::http::request_headers::build_public_auth_request;
#[cfg(test)]
use crate::protocol::chatgpt::codex_client::catalog::capabilities::ASTRA;
use crate::provider_runtime;
use crate::routing::config::HostedAstra;
use crate::routing::config::{ModelInfo, RouteAccountGroupConstraint, RouteConfigSnapshot};
use crate::state::AppState;

mod capabilities;
mod codex;

pub(crate) struct ResolvedVisibleModels {
    hosted: Option<HostedAstra>,
    pub models: Vec<ModelInfo>,
    pub route: Arc<RouteConfigSnapshot>,
    pub group_constraint: Option<RouteAccountGroupConstraint>,
    pub provider_restriction: Option<Vec<String>>,
}

/// GET /v1/models — list available models.
///
/// Returns an OpenAI-compatible model list derived from the route
/// configuration (providers, exact routes, and aliases).
pub async fn handle_models(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    axum::extract::RawQuery(query): axum::extract::RawQuery,
) -> impl IntoResponse {
    let resolved = resolve_visible_models(&state, token.as_deref(), &headers, true).await?;
    let route = &resolved.route;
    let admit = |p: &str, c: &str, m: &str| {
        crate::routing::admission::subject_allowed(&state, route, p, Some(c), m)
    };
    let data: Vec<_> = resolved
        .models
        .into_iter()
        .map(|info| {
            if route.resolve_alias(Some(&info.id)).is_some() {
                return PublicModel {
                    info,
                    reasoning: None,
                    details: Default::default(),
                    modes: Default::default(),
                };
            }
            if let Some(hosted) = &resolved.hosted {
                let groups = resolved
                    .group_constraint
                    .as_ref()
                    .map(|g| g.scoped_to_model(route, Some(&info.id)));
                return PublicModel::hosted(info, hosted, groups.as_ref());
            }
            let declarations = route.codex_declarations(
                &info.id,
                resolved.group_constraint.as_ref(),
                resolved.provider_restriction.as_deref(),
                &admit,
            );
            PublicModel::declared(info, declarations)
        })
        .collect();
    let models = codex::requested(query.as_deref()).then(|| data.iter().map(codex::row).collect());
    Ok::<_, crate::error::GatewayError>(Json(PublicModelList {
        object: "list",
        data,
        models,
    }))
}

pub(crate) async fn resolve_visible_models(
    state: &Arc<AppState>,
    token: Option<&str>,
    headers: &HeaderMap,
    include_codex: bool,
) -> Result<ResolvedVisibleModels, crate::error::GatewayError> {
    let session = crate::auth::authenticate_request(
        state.as_ref(),
        &build_public_auth_request(&state.config, token, headers, "/v1/models", "GET"),
        headers
            .get("x-credential-ref")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string),
    )
    .await?;

    let local_id = crate::local_runtime::access_keys::local_key_id(state, Some(&session));
    let route = state.route_config.snapshot();
    let admit = |p: &str, c: &str, m: &str| {
        crate::routing::admission::subject_allowed(state, &route, p, Some(c), m)
    };
    let mut group_constraint = None;
    let mut provider_restriction = None;
    let mut hosted = None;
    let mut models = if let (Some(local), Some(id)) = (&state.local_runtime, local_id) {
        let (list, groups, providers) = local
            .local_access_models_and_scope_for_snapshot(id, &route, &admit)
            .await?;
        group_constraint = groups;
        provider_restriction = providers;
        list
    } else if let Some(pg_pool) = &state.pg_pool {
        provider_runtime::sweep_cooling_provider_accounts_best_effort(state, 10).await;
        hosted = include_codex.then(HostedAstra::default);
        if let Some(access_key_id) = session.access_key_id.as_deref() {
            crate::db::list_models_for_access_key_admitted(
                pg_pool,
                &state.redis_pool,
                access_key_id,
                &|p, c, m| crate::routing::admission::subject_allowed(state, &route, p, c, m),
                hosted.as_mut(),
            )
            .await?
        } else {
            crate::db::list_models_for_project_admitted(
                pg_pool,
                &session.project_id,
                &|p, c, m| crate::routing::admission::subject_allowed(state, &route, p, c, m),
                hosted.as_mut(),
            )
            .await?
        }
    } else {
        let mut models = route.list_models();
        models.retain(|m| route.has_admitted_candidate(&m.id, None, None, &admit));
        models
    };
    if local_id.is_none() {
        if let Some(groups) =
            crate::access_key_groups::session_constraint(state, Some(&session), &route).await?
        {
            // Group restrictions narrow server entitlements; they never grant a missing bundle right.
            models.retain(|model| {
                route.has_admitted_candidate(&model.id, Some(&groups), None, &admit)
            });
            group_constraint = Some(groups);
        }
    }
    crate::model_availability::filter_published(state, &route, &mut models).await?;
    sort_public_models(&mut models);
    Ok(ResolvedVisibleModels {
        hosted,
        models,
        route,
        group_constraint,
        provider_restriction,
    })
}

pub(crate) fn model_has_gemini_thinking(id: &str) -> bool {
    matches!(
        ReasoningMetadata::for_model(id),
        Some(ReasoningMetadata::Native {
            native_reasoning: NativeReasoning {
                protocol: "gemini_generate_content",
                ..
            }
        })
    )
}

fn sort_public_models(models: &mut [ModelInfo]) {
    models.sort_by(|a, b| {
        a.id.to_ascii_lowercase()
            .cmp(&b.id.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
}

#[derive(Serialize)]
struct PublicModelList {
    object: &'static str,
    data: Vec<PublicModel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    models: Option<Vec<serde_json::Value>>,
}

#[derive(Serialize)]
struct PublicModel {
    #[serde(flatten)]
    info: ModelInfo,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    reasoning: Option<ReasoningMetadata>,
    #[serde(flatten)]
    details: crate::protocol::chatgpt::codex_client::catalog::capabilities::Details,
    #[serde(flatten)]
    modes: codex::Modes,
}

#[derive(Serialize)]
#[serde(untagged)]
enum ReasoningMetadata {
    OpenAi {
        // Client selection hint, not a default injected into upstream requests.
        #[serde(skip_serializing_if = "Option::is_none")]
        default_reasoning_level: Option<&'static str>,
        supported_reasoning_levels: Vec<ReasoningLevel>,
    },
    Native {
        native_reasoning: NativeReasoning,
    },
}

impl ReasoningMetadata {
    // Model-level declarations, not route capability checks. See INTEGRATION_CONTRACT.md.
    fn for_model(id: &str) -> Option<Self> {
        let (default_reasoning_level, supported_reasoning_levels) = match id {
            "gpt-6.2-sol" | "gpt-6.2-astra" | "gpt-6.1-sol" => ("medium", GPT_6_REASONING_LEVELS),
            "gpt-5.5" => ("medium", GPT_5_REASONING_LEVELS),
            "gpt-5.4" | "gpt-5.4-mini" => ("none", GPT_5_REASONING_LEVELS),
            "claude-sonnet-4-6" => return Some(Self::anthropic(&["low", "medium", "high", "max"])),
            "claude-opus-4-7" | "claude-opus-4-8" => {
                return Some(Self::anthropic(&["low", "medium", "high", "xhigh", "max"]))
            }
            "gemini-3.1-pro-preview" => return Some(Self::gemini(&["LOW", "MEDIUM", "HIGH"])),
            "gemini-3-flash-preview" => {
                return Some(Self::gemini(&["MINIMAL", "LOW", "MEDIUM", "HIGH"]))
            }
            _ => return None,
        };
        Some(Self::OpenAi {
            default_reasoning_level: Some(default_reasoning_level),
            supported_reasoning_levels: supported_reasoning_levels.to_vec(),
        })
    }

    fn anthropic(supported_levels: &'static [&'static str]) -> Self {
        Self::Native {
            native_reasoning: NativeReasoning {
                protocol: "anthropic_messages",
                parameter: "output_config.effort",
                supported_levels,
            },
        }
    }

    fn gemini(supported_levels: &'static [&'static str]) -> Self {
        Self::Native {
            native_reasoning: NativeReasoning {
                protocol: "gemini_generate_content",
                parameter: "generationConfig.thinkingConfig.thinkingLevel",
                supported_levels,
            },
        }
    }
}

#[derive(Serialize)]
struct NativeReasoning {
    protocol: &'static str,
    parameter: &'static str,
    supported_levels: &'static [&'static str],
}

#[derive(Serialize, Clone, Copy)]
struct ReasoningLevel {
    effort: &'static str,
    description: &'static str,
}

const LOW: ReasoningLevel = ReasoningLevel {
    effort: "low",
    description: "Faster responses with less reasoning",
};
const MEDIUM: ReasoningLevel = ReasoningLevel {
    effort: "medium",
    description: "Balance response speed and reasoning depth",
};
const HIGH: ReasoningLevel = ReasoningLevel {
    effort: "high",
    description: "Deeper reasoning for complex tasks",
};
const XHIGH: ReasoningLevel = ReasoningLevel {
    effort: "xhigh",
    description: "More reasoning for especially difficult tasks",
};

const GPT_6_REASONING_LEVELS: &[ReasoningLevel] = &[
    LOW,
    MEDIUM,
    HIGH,
    XHIGH,
    ReasoningLevel {
        effort: "max",
        description: "Highest reasoning effort for the hardest tasks",
    },
];

const GPT_5_REASONING_LEVELS: &[ReasoningLevel] = &[
    ReasoningLevel {
        effort: "none",
        description: "Respond without additional reasoning",
    },
    LOW,
    MEDIUM,
    HIGH,
    XHIGH,
];

#[test]
fn public_models_sort_ascii_case_insensitively_then_by_original_id() {
    let mut models =
        ["OpenUncensored/Qwen4", "openai/a", "z", "OpenAI/A", "alpha"].map(|id| ModelInfo {
            id: id.into(),
            object: "model".into(),
            created: 0,
            owned_by: "test".into(),
        });
    sort_public_models(&mut models);
    assert_eq!(
        models.map(|model| model.id),
        ["alpha", "OpenAI/A", "openai/a", "OpenUncensored/Qwen4", "z"]
    );
}
