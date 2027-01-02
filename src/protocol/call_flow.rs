//! Three independent selections. Legacy documents omit this block entirely.
mod preparation;
#[cfg(test)]
mod product_tests;
#[cfg(test)]
mod tests;

use super::request_profile::RequestClientProfile;
pub use preparation::{prepare, PreparedCallFlow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ProviderCallFlow {
    #[serde(default)]
    pub call_adapter: CallAdapter,
    #[serde(default)]
    pub fingerprint_adapter: FingerprintAdapter,
    #[serde(default)]
    pub special_adapter: SpecialAdapter,
    /// Operator declaration for a native Responses relay, never inferred from its fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_compact: Option<bool>,
    /// Deployment-local opt-ins for managed installations with a sealed .env.
    /// Neither the client request nor this setting can grant a target URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub responses_zstd: Option<ResponsesTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub responses_ws_delta: Option<ResponsesTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponsesTarget {
    Off,
    Openai,
    Codex,
    #[cfg(debug_assertions)]
    Loopback,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallAdapter {
    #[default]
    Auto,
    Openai,
    Anthropic,
    Gemini,
    Cohere,
}

impl CallAdapter {
    pub fn adapter(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Openai => Some("openai_compatible"),
            Self::Anthropic => Some("anthropic_compatible"),
            Self::Gemini => Some("gemini_api_compatible"),
            Self::Cohere => Some("cohere_compatible"),
        }
    }

    /// Discovery keeps its verified/negative evidence; a fixed format only narrows it.
    pub fn allows(self, protocol: crate::provider_discovery::DiscoveredProtocol) -> bool {
        use crate::provider_discovery::DiscoveredProtocol as P;
        match self {
            Self::Auto => true,
            Self::Openai => matches!(protocol, P::ChatCompletions | P::Responses),
            Self::Anthropic => protocol == P::Messages,
            // Discovery-only Gemini/Cohere capabilities are not made routing-ready here.
            Self::Gemini | Self::Cohere => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FingerprintAdapter {
    #[default]
    Auto,
    CodexCli,
    ClaudeCli,
    Workbuddy,
    Cpa,
    CpaClaudeCode,
    Antigravity,
    Session,
}

impl FingerprintAdapter {
    pub fn profile(self) -> Option<RequestClientProfile> {
        Some(match self {
            Self::Auto => RequestClientProfile::Auto,
            Self::CodexCli => RequestClientProfile::CodexCli,
            Self::ClaudeCli => RequestClientProfile::ClaudeCli,
            Self::Workbuddy => RequestClientProfile::Workbuddy,
            Self::Cpa => RequestClientProfile::Cpa,
            Self::CpaClaudeCode => RequestClientProfile::CpaClaudeCode,
            Self::Session | Self::Antigravity => return None,
        })
    }
}

impl From<RequestClientProfile> for FingerprintAdapter {
    fn from(value: RequestClientProfile) -> Self {
        match value {
            RequestClientProfile::Auto => Self::Auto,
            RequestClientProfile::CodexCli => Self::CodexCli,
            RequestClientProfile::ClaudeCli => Self::ClaudeCli,
            RequestClientProfile::Workbuddy => Self::Workbuddy,
            RequestClientProfile::Cpa => Self::Cpa,
            RequestClientProfile::CpaClaudeCode => Self::CpaClaudeCode,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialAdapter {
    /// Retain the preset's existing execution owner, including non-text products.
    #[default]
    Auto,
    None,
    Basispoints,
    Dots,
    GeminiWeb,
    GeminiCanvas,
    ChatgptWeb,
    AistudioWeb,
    FlowmusicWeb,
    FlowWeb,
    StitchWeb,
    AntigravityOauth,
    Accio,
    Kiro,
    Freebuff,
    GrokWeb,
    QwenWeb,
    PerplexityWeb,
    ChataibotWeb,
    LumalabsWeb,
    SunoWeb,
    UdioWeb,
}

impl SpecialAdapter {
    pub fn adapter(self) -> Option<&'static str> {
        match self {
            Self::Auto | Self::None => None,
            Self::Basispoints => Some(crate::protocol::chatgpt::basispoints::ADAPTER),
            Self::Dots => Some(crate::protocol::dots::ADAPTER),
            Self::GeminiWeb => Some("gemini_web_compatible"),
            Self::GeminiCanvas => Some("gemini_canvas_web_reverse_compatible"),
            Self::ChatgptWeb => Some("chatgpt_web_reverse_compatible"),
            Self::AistudioWeb => Some("aistudio_web_reverse_compatible"),
            Self::FlowmusicWeb => Some("producer_compatible"),
            Self::FlowWeb => Some("flow_web_compatible"),
            Self::StitchWeb => Some("stitch_web_compatible"),
            Self::AntigravityOauth => Some(crate::protocol::antigravity::ADAPTER),
            Self::Accio => Some("accio_compatible"),
            Self::Kiro => Some("kiro_compatible"),
            Self::Freebuff => Some("freebuff_compatible"),
            Self::GrokWeb => Some("grok_compatible"),
            Self::QwenWeb => Some("qwen_web_compatible"),
            Self::PerplexityWeb => Some(crate::protocol::perplexity_web::material::ADAPTER),
            Self::ChataibotWeb => Some("chataibot_compatible"),
            Self::LumalabsWeb => Some("lumalabs_compatible"),
            Self::SunoWeb => Some("suno_compatible"),
            Self::UdioWeb => Some("udio_compatible"),
        }
    }
}
