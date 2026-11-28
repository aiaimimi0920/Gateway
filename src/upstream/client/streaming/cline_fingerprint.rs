//! Stable software identity captured from the native Cline CLI, not session or machine identity.
use crate::protocol::request_profile::RequestClientProfile;
use crate::routing::candidate::ProviderAccountPayload;
use crate::upstream::common::RequestPlan;
use rquest::header::{HeaderMap, HeaderValue};

const BASE: &str = "https://api.cline.bot/api/v1";
pub(super) const CHAT: &str = "https://api.cline.bot/api/v1/chat/completions";
const SOFTWARE: &[(&str, &str)] = &[
    (
        "user-agent",
        "Cline/3.0.76 ai-sdk-openai-compatible/3.0.67 ai-sdk-provider-utils/5.0.58 bun/1.4.2",
    ),
    ("http-referer", "https://cline.bot"),
    ("x-client-type", "cline-cli"),
    ("x-client-version", "3.0.76"),
    ("x-core-version", "0.2.2"),
    ("x-platform", "cli"),
    ("x-platform-version", "3.0.76"),
    ("x-title", "Cline"),
    ("accept", "*/*"),
];

pub(super) fn apply(
    payload: &ProviderAccountPayload,
    plan: &RequestPlan,
    headers: &mut HeaderMap,
    task: Option<&str>,
) -> bool {
    if payload.canonical_adapter() != "openai_compatible"
        || payload.base_url.trim_end_matches('/') != BASE
        || plan.method != rquest::Method::POST
        || plan.url != CHAT
    {
        return false;
    }
    use crate::http::request_headers::cline_task;
    let id = task
        .filter(|id| cline_task::valid(id))
        .map(str::to_owned)
        .or_else(|| {
            headers
                .get("x-task-id")?
                .to_str()
                .ok()
                .filter(|id| cline_task::valid(id))
                .map(str::to_owned)
        })
        .unwrap_or_else(cline_task::fresh);
    headers.insert(
        "x-task-id",
        HeaderValue::from_str(&id).expect("validated Cline task id"),
    );
    if payload.request_client_profile.unwrap_or_default() != RequestClientProfile::Auto {
        return false;
    }
    // Auto may already have selected the Codex or Claude identity from the model.
    // Keep provider auth and response negotiation, not the previous client's identity.
    let foreign: Vec<_> = headers
        .keys()
        .filter(|key| {
            let k = key.as_str();
            k.starts_with("x-stainless-")
                || k.starts_with("x-codex-")
                || k.starts_with("x-openai-")
                || matches!(
                    k,
                    "originator"
                        | "version"
                        | "x-app"
                        | "anthropic-dangerous-direct-browser-access"
                )
        })
        .cloned()
        .collect();
    for key in foreign {
        headers.remove(key);
    }
    for &(name, value) in SOFTWARE {
        headers.insert(name, HeaderValue::from_static(value));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        preset::{compile_provider_account, get_builtin_preset, AccountOverrides},
        protocol::responses,
    };
    use serde_json::json;

    #[test]
    fn cline_fingerprint_follows_final_target_and_respects_explicit_selection() {
        let overrides: AccountOverrides = serde_json::from_value(json!({"base_url":BASE,
            "api_key":"fixture","headers":{"X-Response-Format":"openai"}}))
        .unwrap();
        let mut account =
            compile_provider_account(&get_builtin_preset("openai").unwrap(), &overrides);
        // The route config, not AccountOverrides, supplies the catalog's Chat-only path.
        account.chat_completions_path = Some("/chat/completions".into());
        let req = responses::normalize_responses(json!({"input":"hello"})).unwrap();
        for model in ["openai/gpt-5", "anthropic/claude-sonnet"] {
            let mut plan = crate::upstream::openai_compatible_request_plan::build_request_plan(
                &account, &req, model, true,
            )
            .unwrap();
            let mut h =
                crate::upstream::headers::build_inference_headers(&account, &req, model, None);
            assert!(apply(&account, &plan, &mut h, None));
            assert!(crate::http::request_headers::cline_task::valid(
                h["x-task-id"].to_str().unwrap()
            ));
            assert!(apply(&account, &plan, &mut h, Some("1795828905049_12abc")));
            assert_eq!(h["x-task-id"], "1795828905049_12abc");
            for &(k, v) in SOFTWARE {
                assert_eq!(h[k], v);
            }
            for key in ["originator", "x-app", "x-stainless-lang", "x-is-multiroot"] {
                assert!(!h.contains_key(key));
            }
            assert_eq!(h["authorization"], "Bearer fixture");
            assert_eq!(h["x-response-format"], "openai");
            plan.url = "https://example.invalid/api/v1/chat/completions".into();
            let mut other = HeaderMap::new();
            assert!(!apply(
                &account,
                &plan,
                &mut other,
                Some("1795828905049_12abc")
            ));
            assert!(!other.contains_key("x-task-id"));
            plan.url = CHAT.into();
            account.request_client_profile = Some(RequestClientProfile::CodexCli);
            assert!(!apply(&account, &plan, &mut other, Some("bad")));
            assert!(crate::http::request_headers::cline_task::valid(
                other["x-task-id"].to_str().unwrap()
            ));
            account.request_client_profile = None;
        }
    }
}
