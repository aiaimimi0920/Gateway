//! Endpoint capabilities, protocol bridging and execution-mode policy.

use super::{
    is_search_api_adapter_name, ProviderAccountPayload, ProviderExecutionMode,
    AISTUDIO_WEB_REVERSE_COMPATIBLE_ADAPTER, GEMINI_CANVAS_WEB_REVERSE_MODULAR_COMPATIBLE_ADAPTER,
    SEARCH_API_COMPATIBLE_ADAPTER,
};
use crate::protocol::canonical::EndpointKind;

impl ProviderAccountPayload {
    /// Passthrough only for a discovered, selected native wire with untouched tools.
    pub fn is_discovered_native(
        &self,
        req: &crate::protocol::canonical::CanonicalRelayRequest,
    ) -> bool {
        if matches!(
            (req.protocol_family, self.adapter.as_str()),
            (
                crate::protocol::canonical::ProtocolFamily::DashScope,
                "dashscope_compatible"
            ) | (
                crate::protocol::canonical::ProtocolFamily::DashScopeMultimodal,
                "dashscope_multimodal_compatible"
            )
        ) {
            return true;
        }
        if self.discovered_protocols.is_empty() {
            return false;
        }
        let requested = crate::routing::protocol_resolution::requested_wire_protocol_family(req);
        self.discovered_protocols.iter().any(|c| {
            requested.as_deref() == Some(c.protocol.family())
                && self.base_url == c.api_base
                && match c.protocol {
                    crate::provider_discovery::DiscoveredProtocol::ChatCompletions => {
                        self.adapter == "openai_compatible"
                            && self.chat_completions_path.is_some()
                            && self.responses_path.is_none()
                    }
                    crate::provider_discovery::DiscoveredProtocol::Responses => {
                        self.adapter == "openai_compatible"
                            && self.responses_path.is_some()
                            && self.chat_completions_path.is_none()
                    }
                    crate::provider_discovery::DiscoveredProtocol::Messages => {
                        self.adapter == "anthropic_compatible"
                    }
                    _ => false,
                }
        })
    }
    pub fn canonical_adapter(&self) -> &str {
        if self.adapter == crate::protocol::chatgpt::basispoints::ADAPTER {
            "openai_compatible"
        } else if is_search_api_adapter_name(&self.adapter) {
            SEARCH_API_COMPATIBLE_ADAPTER
        } else {
            self.adapter.as_str()
        }
    }

    pub fn bridges_openai_text_endpoint_to_responses(&self, endpoint_kind: EndpointKind) -> bool {
        if crate::protocol::qwen::workspace_api::owns_payload(self)
            || crate::protocol::nous_portal::business::owns_payload(self)
            || crate::protocol::sensenova::owns_payload(self)
            || crate::protocol::commandcode::owns_payload(self)
            || crate::protocol::lobsterai::owns_payload(self)
            || crate::protocol::sap_aicore::owns_payload(self)
            || crate::protocol::quick_oauth::owns_payload(self)
            || crate::protocol::agnes::owns_payload(self)
            || crate::protocol::amd_radeon::owns_payload(self)
            || crate::protocol::opencode::owns_payload(self)
            || crate::protocol::cloudflare_workers_ai::owns_payload(self)
        {
            return false;
        }
        if self.canonical_adapter() != "openai_compatible" || self.responses_path.is_none() {
            return false;
        }

        match endpoint_kind {
            EndpointKind::ChatCompletions => self.chat_completions_path.is_none(),
            EndpointKind::Messages => true,
            EndpointKind::Completions => {
                self.completions_path.is_none() && self.chat_completions_path.is_none()
            }
            _ => false,
        }
    }

    pub fn bridges_openai_responses_to_chat_completions(
        &self,
        endpoint_kind: EndpointKind,
    ) -> bool {
        if crate::protocol::sensenova::owns_payload(self)
            || crate::protocol::opencode::owns_payload(self)
            || crate::protocol::sap_aicore::native_responses::selected(self, endpoint_kind)
            || (crate::protocol::commandcode::owns_payload(self) && self.responses_path.is_some())
        {
            return false;
        }
        if crate::protocol::qwen::workspace_api::owns_payload(self)
            || crate::protocol::nous_portal::business::owns_payload(self)
            || crate::protocol::commandcode::owns_payload(self)
            || crate::protocol::lobsterai::owns_payload(self)
            || crate::protocol::sap_aicore::owns_payload(self)
            || crate::protocol::quick_oauth::owns_payload(self)
            || crate::protocol::amd_radeon::owns_payload(self)
        {
            return endpoint_kind == EndpointKind::Responses;
        }
        if self.canonical_adapter() != "openai_compatible" {
            return false;
        }

        matches!(endpoint_kind, EndpointKind::Responses)
            && self.responses_path.is_none()
            && (self.chat_completions_path.is_some()
                || crate::preset::is_mistral_official_payload(self))
    }

    pub fn prefers_forced_streaming_responses(&self, endpoint_kind: EndpointKind) -> bool {
        if !self.discovered_protocols.is_empty() && endpoint_kind == EndpointKind::Responses {
            return false;
        }
        if self.canonical_adapter() != "openai_compatible" {
            return false;
        }

        if self.bridges_openai_text_endpoint_to_responses(endpoint_kind) {
            return true;
        }

        matches!(endpoint_kind, EndpointKind::Responses)
            && self.responses_path.is_some()
            && self.chat_completions_path.is_none()
    }

    pub fn supports_search_endpoint(&self, endpoint_kind: EndpointKind) -> bool {
        match endpoint_kind {
            EndpointKind::Search => self.search_path.is_some(),
            EndpointKind::Fetch => self.fetch_path.is_some(),
            EndpointKind::ResearchCreate
            | EndpointKind::ResearchList
            | EndpointKind::ResearchGet => self.research_path.is_some(),
            EndpointKind::CreditsBalance => self.balance_path.is_some(),
            EndpointKind::SystemOne => crate::protocol::commandcode::owns_payload(self),
            EndpointKind::ChatCompletions
            | EndpointKind::Completions
            | EndpointKind::Embeddings
            | EndpointKind::ImagesGenerations
            | EndpointKind::ImagesEdits
            | EndpointKind::MusicGenerations
            | EndpointKind::VideosGenerations
            | EndpointKind::AudioTranscriptions
            | EndpointKind::AudioSpeech
            | EndpointKind::Messages
            | EndpointKind::Responses => true,
        }
    }

    pub fn resolve_execution_mode(&self, endpoint_kind: EndpointKind) -> ProviderExecutionMode {
        // A transport invariant, not a preference: old saved overrides cannot re-enable browsers.
        if self.adapter == GEMINI_CANVAS_WEB_REVERSE_MODULAR_COMPATIBLE_ADAPTER
            || self.adapter == AISTUDIO_WEB_REVERSE_COMPATIBLE_ADAPTER
            || self.adapter == "flow_web_compatible"
            || self.adapter == "stitch_web_compatible"
            || self.adapter == crate::protocol::antigravity::ADAPTER
            || crate::protocol::quick_oauth::owns_payload(self)
            || self.call_flow.is_some_and(|flow| {
                flow.special_adapter == crate::protocol::call_flow::SpecialAdapter::FlowmusicWeb
            })
        {
            return ProviderExecutionMode::DirectHttp;
        }
        let endpoint_key = endpoint_kind_key(endpoint_kind);
        if let Some(mode) = self
            .endpoint_execution_modes
            .as_ref()
            .and_then(|overrides| overrides.get(endpoint_key))
            .copied()
        {
            return mode;
        }
        if self.adapter == "producer_compatible"
            && matches!(endpoint_kind, EndpointKind::VideosGenerations)
        {
            return ProviderExecutionMode::BrowserBacked;
        }
        self.execution_mode
            .unwrap_or_else(|| default_execution_mode_for_adapter(&self.adapter))
    }
}

fn default_execution_mode_for_adapter(adapter: &str) -> ProviderExecutionMode {
    match adapter {
        "lumalabs_compatible" | "udio_compatible" => ProviderExecutionMode::BrowserBacked,
        _ => ProviderExecutionMode::DirectHttp,
    }
}

fn endpoint_kind_key(endpoint_kind: EndpointKind) -> &'static str {
    match endpoint_kind {
        EndpointKind::ChatCompletions => "chat_completions",
        EndpointKind::Completions => "completions",
        EndpointKind::Embeddings => "embeddings",
        EndpointKind::ImagesGenerations => "images_generations",
        EndpointKind::ImagesEdits => "images_edits",
        EndpointKind::MusicGenerations => "music_generations",
        EndpointKind::VideosGenerations => "videos_generations",
        EndpointKind::AudioTranscriptions => "audio_transcriptions",
        EndpointKind::AudioSpeech => "audio_speech",
        EndpointKind::Messages => "messages",
        EndpointKind::Responses => "responses",
        EndpointKind::Search => "search",
        EndpointKind::Fetch => "fetch",
        EndpointKind::ResearchCreate => "research_create",
        EndpointKind::ResearchList => "research_list",
        EndpointKind::ResearchGet => "research_get",
        EndpointKind::CreditsBalance => "credits_balance",
        EndpointKind::SystemOne => "systemone",
    }
}

#[cfg(test)]
mod canvas_http_tests {
    use super::*;

    #[test]
    fn aistudio_saved_overrides_cannot_launch_a_browser() {
        let payload: ProviderAccountPayload = serde_json::from_value(serde_json::json!({
            "adapter":"aistudio_web_reverse_compatible", "base_url":"https://aistudio.google.com",
            "api_key":"", "execution_mode":"browser_backed",
            "endpoint_execution_modes":{"chat_completions":"browser_backed","images_generations":"browser_backed"}
        })).unwrap();
        for endpoint in [
            EndpointKind::ChatCompletions,
            EndpointKind::ImagesGenerations,
            EndpointKind::Embeddings,
        ] {
            assert_eq!(
                payload.resolve_execution_mode(endpoint),
                ProviderExecutionMode::DirectHttp
            );
        }
    }

    #[test]
    fn canvas_http_transport_overrides_old_saved_browser_preferences() {
        let payload: ProviderAccountPayload = serde_json::from_value(serde_json::json!({
            "adapter":"gemini_canvas_web_reverse_compatible", "base_url":"https://gemini.google.com",
            "api_key":"", "execution_mode":"browser_backed",
            "endpoint_execution_modes":{"chat_completions":"browser_backed","audio_speech":"browser_backed"}
        })).unwrap();
        for endpoint in [
            EndpointKind::ChatCompletions,
            EndpointKind::ImagesGenerations,
            EndpointKind::AudioSpeech,
            EndpointKind::AudioTranscriptions,
            EndpointKind::VideosGenerations,
        ] {
            assert_eq!(
                payload.resolve_execution_mode(endpoint),
                ProviderExecutionMode::DirectHttp
            );
        }
    }
}
