#[cfg(feature = "line-accio-web-reverse-api")]
#[path = "accio/mod.rs"]
pub mod accio;
#[cfg(not(feature = "line-accio-web-reverse-api"))]
#[path = "accio_disabled.rs"]
pub mod accio;
pub mod accio_oauth;
pub mod agnes;
pub mod aistudio_web;
pub mod amd_radeon;
pub mod anthropic;
pub mod anthropic_messages;
pub mod antigravity;
pub mod azure_openai;
pub mod bedrock_converse;
pub mod bedrock_turn;
pub mod call_flow;
pub mod canonical;
#[cfg(test)]
mod canonical_wire_tests;
#[cfg(feature = "line-chataibot-web-reverse")]
#[path = "chataibot/mod.rs"]
pub mod chataibot;
#[cfg(not(feature = "line-chataibot-web-reverse"))]
#[path = "chataibot_disabled.rs"]
pub mod chataibot;
pub mod chatgpt;
pub mod claude_wire;
pub mod cloudflare_workers_ai;
pub mod codex_wire;
pub mod cohere;
pub mod commandcode;
pub mod copilot;
pub(crate) mod cursor_auth;
pub(crate) mod cursor_remote;
pub mod dashscope;
pub mod dim_oauth;
pub mod dots;
#[cfg(all(test, feature = "line-dots-cloud-session-api"))]
mod dots_integration_tests;
pub mod freebuff;
pub mod freebuff_login;
pub mod gemini;
pub mod gemini_api;
pub mod gemini_business;
pub mod gemini_canvas;
pub mod gemini_web;
#[cfg(feature = "line-grok-web-reverse-api")]
#[path = "grok/mod.rs"]
pub mod grok;
#[cfg(not(feature = "line-grok-web-reverse-api"))]
#[path = "grok_disabled.rs"]
pub mod grok;
pub mod grok_oauth;
pub mod hooks;
pub(crate) mod images_ingress;
pub mod kilo_free;
#[cfg(feature = "line-kiro-official-vendor-api")]
pub mod kiro;
#[cfg(not(feature = "line-kiro-official-vendor-api"))]
#[path = "kiro_disabled.rs"]
pub mod kiro;
pub mod kiro_api_key;
pub mod kiro_oauth;
pub mod lobsterai;
pub(crate) mod loopback_callback;
pub mod luma_agents;
pub mod luma_inference;
#[cfg(all(test, feature = "line-lumalabs-inference-official-api"))]
mod luma_inference_tests;
pub mod luma_mcp;
pub mod luma_oauth;
#[cfg(feature = "line-lumalabs-web-reverse-api")]
pub mod lumalabs;
#[cfg(not(feature = "line-lumalabs-web-reverse-api"))]
#[path = "lumalabs_disabled.rs"]
pub mod lumalabs;
pub mod minimax;
pub mod model_declaration;
mod native_text_request;
pub mod nous_portal;
pub mod openai;
mod openai_tool_wire;
mod output_format;
pub mod perplexity_web;
pub mod producer;
pub mod quick_oauth;
pub mod qwen;
pub mod qwen_web;
pub mod registry;
pub mod request_profile;
pub mod response_sources;
#[cfg(test)]
mod response_sources_stream_tests;
#[cfg(test)]
mod response_sources_tests;
pub mod responses;
pub mod sap_aicore;
#[cfg(feature = "family-search-api-compatible-official-api")]
pub mod search_api;
#[cfg(not(feature = "family-search-api-compatible-official-api"))]
#[path = "search_api_disabled.rs"]
pub mod search_api;
pub mod sensenova;
pub mod sse_parse;
pub(crate) mod stream_decode;
pub mod stream_error;
mod stream_error_legacy;
#[cfg(test)]
pub(crate) mod stream_error_test_support;
#[cfg(test)]
mod stream_transport_tests;
#[cfg(feature = "line-suno-web-reverse-api")]
pub mod suno;
#[cfg(not(feature = "line-suno-web-reverse-api"))]
#[path = "suno_disabled.rs"]
pub mod suno;
pub mod together;
pub mod token_counting;
pub mod tool_choice;
pub mod tool_inject;
#[cfg(feature = "line-udio-web-reverse-api")]
pub mod udio;
#[cfg(not(feature = "line-udio-web-reverse-api"))]
#[path = "udio_disabled.rs"]
pub mod udio;
pub(crate) mod unique_json;
pub(crate) mod upstream_body;
pub(crate) mod vercel_free;
pub mod vertex_express;
pub mod vertex_oauth;
pub mod vertex_turn;
pub mod workbuddy;
pub mod workbuddy_wire;
pub mod xfyun_websocket;

// Legacy compatibility alias for older imports. New code should use
// `crate::protocol::search_api`.
pub use search_api as linkup;
mod generation_parameters;
pub mod mimo;
pub mod opencode;
pub mod zenmux;
