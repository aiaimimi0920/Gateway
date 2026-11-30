#![recursion_limit = "256"]
//! Consolidated integration contract suite (web_and_media_contracts) to reduce redundant binary linking.
#[path = "consolidated_suites/web_and_media_contracts/chatgpt_catalog_key_import_contract.rs"]
mod chatgpt_catalog_key_import_contract;
#[path = "consolidated_suites/web_and_media_contracts/chatgpt_web_stream_ingress_contract.rs"]
mod chatgpt_web_stream_ingress_contract;
#[path = "consolidated_suites/web_and_media_contracts/codex_application_contract.rs"]
mod codex_application_contract;
#[path = "consolidated_suites/web_and_media_contracts/flow_web_contract.rs"]
mod flow_web_contract;
#[path = "consolidated_suites/web_and_media_contracts/flowmusic_live.rs"]
mod flowmusic_live;
#[path = "consolidated_suites/web_and_media_contracts/flowmusic_managed_ingress_contract.rs"]
mod flowmusic_managed_ingress_contract;
#[path = "consolidated_suites/web_and_media_contracts/flowmusic_music_ingress_contract.rs"]
mod flowmusic_music_ingress_contract;
#[path = "consolidated_suites/web_and_media_contracts/gateway_mature_phases_contract.rs"]
mod gateway_mature_phases_contract;
#[path = "consolidated_suites/web_and_media_contracts/gemini_canvas_host_ingress_contract.rs"]
mod gemini_canvas_host_ingress_contract;
#[path = "consolidated_suites/web_and_media_contracts/gemini_web_cookie_chain_contract.rs"]
mod gemini_web_cookie_chain_contract;
#[path = "consolidated_suites/web_and_media_contracts/gemini_web_http_checkpoint_contract.rs"]
mod gemini_web_http_checkpoint_contract;
#[path = "consolidated_suites/web_and_media_contracts/gemini_web_ingress_contract.rs"]
mod gemini_web_ingress_contract;
#[path = "consolidated_suites/web_and_media_contracts/gemini_web_media_ingress_contract.rs"]
mod gemini_web_media_ingress_contract;
#[path = "consolidated_suites/web_and_media_contracts/gemini_web_speech_contract.rs"]
mod gemini_web_speech_contract;
#[path = "consolidated_suites/web_and_media_contracts/image_edit_ingress_limits.rs"]
mod image_edit_ingress_limits;
#[cfg(feature = "line-lumalabs-agents-official-api")]
#[path = "consolidated_suites/web_and_media_contracts/luma_agents_console_contract.rs"]
mod luma_agents_console_contract;
#[cfg(feature = "line-lumalabs-agents-official-api")]
#[path = "consolidated_suites/web_and_media_contracts/luma_agents_local_contract.rs"]
mod luma_agents_local_contract;
#[path = "consolidated_suites/web_and_media_contracts/luma_mcp_secret_contract.rs"]
mod luma_mcp_secret_contract;
#[cfg(all(
    feature = "line-lumalabs-web-reverse-api",
    feature = "line-suno-web-reverse-api",
    feature = "line-udio-web-reverse-api"
))]
#[path = "consolidated_suites/web_and_media_contracts/media_worker_error_contract.rs"]
mod media_worker_error_contract;
#[path = "consolidated_suites/web_and_media_contracts/perplexity_web_management_contract.rs"]
mod perplexity_web_management_contract;
#[cfg(all(feature = "dev-protocol-override", debug_assertions))]
#[path = "consolidated_suites/web_and_media_contracts/protocol_target_live_contract.rs"]
mod protocol_target_live_contract;
#[path = "consolidated_suites/web_and_media_contracts/protocol_target_matrix_contract.rs"]
mod protocol_target_matrix_contract;
#[path = "consolidated_suites/web_and_media_contracts/provider_discovery_identity_contract.rs"]
mod provider_discovery_identity_contract;
#[path = "consolidated_suites/web_and_media_contracts/qwen_console_keep_consumers_contract.rs"]
mod qwen_console_keep_consumers_contract;
#[path = "consolidated_suites/web_and_media_contracts/qwen_console_management_contract.rs"]
mod qwen_console_management_contract;
#[path = "consolidated_suites/web_and_media_contracts/qwen_console_secret_contract.rs"]
mod qwen_console_secret_contract;
#[path = "consolidated_suites/web_and_media_contracts/qwen_parent_endpoint_management_contract.rs"]
mod qwen_parent_endpoint_management_contract;
#[cfg(feature = "line-qwen-web-reverse")]
#[path = "consolidated_suites/web_and_media_contracts/qwen_web_terminal_contract.rs"]
mod qwen_web_terminal_contract;
#[path = "consolidated_suites/web_and_media_contracts/reference_routing_contract.rs"]
mod reference_routing_contract;
#[path = "consolidated_suites/web_and_media_contracts/reference_stream_runtime_contract.rs"]
mod reference_stream_runtime_contract;
#[path = "consolidated_suites/web_and_media_contracts/search_fetch_tools_contract.rs"]
mod search_fetch_tools_contract;
#[path = "consolidated_suites/web_and_media_contracts/search_tool_audit_attribution_contract.rs"]
mod search_tool_audit_attribution_contract;
#[path = "consolidated_suites/web_and_media_contracts/smart_routing_contract.rs"]
mod smart_routing_contract;
#[path = "consolidated_suites/web_and_media_contracts/sse_typed_pipeline_contract.rs"]
mod sse_typed_pipeline_contract;
#[path = "consolidated_suites/web_and_media_contracts/stitch_web_contract.rs"]
mod stitch_web_contract;
#[path = "consolidated_suites/web_and_media_contracts/stitch_web_live.rs"]
mod stitch_web_live;
