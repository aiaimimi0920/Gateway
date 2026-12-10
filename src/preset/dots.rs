//! Dots is an explicit ASB session channel, not the Codex Responses endpoint.
use super::ProviderPreset;
use crate::{protocol::dots, routing::candidate::ProviderExecutionMode};
use std::collections::HashMap;

pub fn dots_preset() -> ProviderPreset {
    ProviderPreset {
        id: "dots".into(),
        adapter: dots::ADAPTER.into(),
        auth_mode: Some(dots::AUTH_MODE.into()),
        default_model: None,
        headers: HashMap::new(),
        extra_body: HashMap::new(),
        anthropic_version: None,
        beta_headers: None,
        auth_header_name: None,
        responses_path: None,
        chat_completions_path: None,
        messages_path: None,
        search_path: None,
        fetch_path: None,
        research_path: None,
        balance_path: None,
        search_query_field: None,
        fetch_urls_field: None,
        session_auth: None,
        execution_mode: Some(ProviderExecutionMode::DirectHttp),
        endpoint_execution_modes: None,
    }
}
