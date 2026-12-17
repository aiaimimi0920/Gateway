#![recursion_limit = "256"]
//! Consolidated integration contract suite (routing_and_console) to reduce redundant binary linking.

#[path = "consolidated_suites/routing_and_console/account_discovery_authorization_contract.rs"]
mod account_discovery_authorization_contract;
#[path = "consolidated_suites/routing_and_console/account_discovery_contract.rs"]
mod account_discovery_contract;
#[path = "consolidated_suites/routing_and_console/account_discovery_known_models_contract.rs"]
mod account_discovery_known_models_contract;
#[path = "consolidated_suites/routing_and_console/account_model_directory_contract.rs"]
mod account_model_directory_contract;
#[path = "consolidated_suites/routing_and_console/account_protocol_routing_contract.rs"]
mod account_protocol_routing_contract;
#[path = "consolidated_suites/routing_and_console/background_discovery_contract.rs"]
mod background_discovery_contract;
#[path = "consolidated_suites/routing_and_console/bedrock_console_keepalive_contract.rs"]
mod bedrock_console_keepalive_contract;
#[path = "consolidated_suites/routing_and_console/bedrock_console_secret_contract.rs"]
mod bedrock_console_secret_contract;
#[path = "consolidated_suites/routing_and_console/console_backup_contract.rs"]
mod console_backup_contract;
#[path = "consolidated_suites/routing_and_console/console_config_contract.rs"]
mod console_config_contract;
#[path = "consolidated_suites/routing_and_console/console_diagnostics_contract.rs"]
mod console_diagnostics_contract;
#[path = "consolidated_suites/routing_and_console/console_document_contract.rs"]
mod console_document_contract;
#[path = "consolidated_suites/routing_and_console/console_google_web_json_contract.rs"]
mod console_google_web_json_contract;
#[path = "consolidated_suites/routing_and_console/console_hot_reload_contract.rs"]
mod console_hot_reload_contract;
#[path = "consolidated_suites/routing_and_console/console_lan_sharing_contract.rs"]
mod console_lan_sharing_contract;
#[path = "consolidated_suites/routing_and_console/console_local_runtime_contract.rs"]
mod console_local_runtime_contract;
#[path = "consolidated_suites/routing_and_console/console_management_contract.rs"]
mod console_management_contract;
#[path = "consolidated_suites/routing_and_console/console_management_sensitive_contract.rs"]
mod console_management_sensitive_contract;
#[path = "consolidated_suites/routing_and_console/console_model_recovery_contract.rs"]
mod console_model_recovery_contract;
#[path = "consolidated_suites/routing_and_console/console_named_test_plan_contract.rs"]
mod console_named_test_plan_contract;
#[path = "consolidated_suites/routing_and_console/console_persistence_contract.rs"]
mod console_persistence_contract;
#[path = "consolidated_suites/routing_and_console/console_provider_toggle_health_contract.rs"]
mod console_provider_toggle_health_contract;
#[path = "consolidated_suites/routing_and_console/console_proxy_contract.rs"]
mod console_proxy_contract;
#[path = "consolidated_suites/routing_and_console/console_redis_live_contract.rs"]
mod console_redis_live_contract;
#[path = "consolidated_suites/routing_and_console/console_session_contract.rs"]
mod console_session_contract;
#[path = "consolidated_suites/routing_and_console/console_test_plan_multi_account_contract.rs"]
mod console_test_plan_multi_account_contract;
#[path = "consolidated_suites/routing_and_console/console_test_policy_bounds_contract.rs"]
mod console_test_policy_bounds_contract;
#[path = "consolidated_suites/routing_and_console/console_test_policy_contract.rs"]
mod console_test_policy_contract;
#[path = "consolidated_suites/routing_and_console/console_transaction_contract.rs"]
mod console_transaction_contract;
#[path = "consolidated_suites/routing_and_console/console_transaction_fence_redis_contract.rs"]
mod console_transaction_fence_redis_contract;
#[path = "consolidated_suites/routing_and_console/console_transaction_runtime_contract.rs"]
mod console_transaction_runtime_contract;
#[cfg(feature = "management-ui")]
#[path = "consolidated_suites/routing_and_console/console_ui_assets_contract.rs"]
mod console_ui_assets_contract;
#[path = "consolidated_suites/routing_and_console/console_web_session_restart_contract.rs"]
mod console_web_session_restart_contract;
#[path = "consolidated_suites/routing_and_console/cursor_local_auto/mod.rs"]
mod cursor_local_auto;
#[cfg(windows)]
#[path = "consolidated_suites/routing_and_console/cursor_official_fixed/mod.rs"]
mod cursor_official_fixed;
#[path = "consolidated_suites/routing_and_console/gemini_native_models_contract.rs"]
mod gemini_native_models_contract;
#[path = "consolidated_suites/routing_and_console/model_catalog_reasoning_contract.rs"]
mod model_catalog_reasoning_contract;
#[path = "consolidated_suites/routing_and_console/model_evidence_contract.rs"]
mod model_evidence_contract;
#[path = "consolidated_suites/routing_and_console/operator_summary_contract.rs"]
mod operator_summary_contract;
#[path = "consolidated_suites/routing_and_console/provider_discovery_alias_contract.rs"]
mod provider_discovery_alias_contract;
#[path = "consolidated_suites/routing_and_console/qwen_catalog_binding_contract.rs"]
mod qwen_catalog_binding_contract;
#[path = "consolidated_suites/routing_and_console/retired_provider_preset_contract.rs"]
mod retired_provider_preset_contract;
#[path = "consolidated_suites/routing_and_console/route_credential_enabled_contract.rs"]
mod route_credential_enabled_contract;
