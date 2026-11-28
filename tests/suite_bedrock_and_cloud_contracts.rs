//! Consolidated integration contract suite (bedrock_and_cloud_contracts) to reduce redundant binary linking.
#[path = "consolidated_suites/bedrock_and_cloud_contracts/accio_console_management_contract.rs"]
mod accio_console_management_contract;
#[cfg(feature = "line-accio-web-reverse-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/accio_legacy_db_reader_contract.rs"]
mod accio_legacy_db_reader_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/accio_oauth_management_contract.rs"]
mod accio_oauth_management_contract;
#[cfg(feature = "line-accio-web-reverse-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/accio_relay_wire_contract.rs"]
mod accio_relay_wire_contract;
#[cfg(feature = "line-accio-web-reverse-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/accio_stream_admission_contract.rs"]
mod accio_stream_admission_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/antigravity_contract.rs"]
mod antigravity_contract;
#[cfg(feature = "cpa-rust-transport")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/antigravity_fingerprint_contract.rs"]
mod antigravity_fingerprint_contract;
#[cfg(feature = "cpa-rust-transport")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/antigravity_http_fingerprint_contract.rs"]
mod antigravity_http_fingerprint_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_console_management_contract.rs"]
mod bedrock_console_management_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_eventstream_contract.rs"]
mod bedrock_eventstream_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_exception_contract.rs"]
mod bedrock_exception_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_generation_wire_contract.rs"]
mod bedrock_generation_wire_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_long_model_contract.rs"]
mod bedrock_long_model_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_native_outbound_contract.rs"]
mod bedrock_native_outbound_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_native_outbound_limits_contract.rs"]
mod bedrock_native_outbound_limits_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_native_pipeline_contract.rs"]
mod bedrock_native_pipeline_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_native_pipeline_usage_contract.rs"]
mod bedrock_native_pipeline_usage_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_native_route_contract.rs"]
mod bedrock_native_route_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_pipeline_eventstream_contract.rs"]
mod bedrock_pipeline_eventstream_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_public_history_contract.rs"]
mod bedrock_public_history_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_public_tcp_contract.rs"]
mod bedrock_public_tcp_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_reasoning_response_contract.rs"]
mod bedrock_reasoning_response_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_reasoning_route_contract.rs"]
mod bedrock_reasoning_route_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_reasoning_stream_contract.rs"]
mod bedrock_reasoning_stream_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_signed_history_contract.rs"]
mod bedrock_signed_history_contract;
#[cfg(feature = "family-bedrock-converse-official-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/bedrock_upstream_eventstream_contract.rs"]
mod bedrock_upstream_eventstream_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/cohere_relay_wire_contract.rs"]
mod cohere_relay_wire_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/dashscope_bridge_contract.rs"]
mod dashscope_bridge_contract;
#[cfg(feature = "line-kiro-official-vendor-api")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/kiro_api_key_console_contract.rs"]
mod kiro_api_key_console_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/kiro_console_admission_contract.rs"]
mod kiro_console_admission_contract;
#[path = "consolidated_suites/bedrock_and_cloud_contracts/kiro_oauth_context_contract.rs"]
mod kiro_oauth_context_contract;
#[cfg(feature = "line-google-agent-platform-official")]
#[path = "consolidated_suites/bedrock_and_cloud_contracts/vertex_express_console_contract.rs"]
mod vertex_express_console_contract;
