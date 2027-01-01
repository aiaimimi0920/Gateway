#![recursion_limit = "256"]
//! Consolidated integration contract suite (runtime_and_storage) to reduce redundant binary linking.

#[path = "consolidated_suites/runtime_and_storage/browser_executor_runtime_contract.rs"]
mod browser_executor_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/http_client_connection_contract.rs"]
mod http_client_connection_contract;
#[path = "consolidated_suites/runtime_and_storage/http_client_proxy_contract.rs"]
mod http_client_proxy_contract;
#[path = "consolidated_suites/runtime_and_storage/local_storage_pipeline_contract.rs"]
mod local_storage_pipeline_contract;
#[path = "consolidated_suites/runtime_and_storage/nous_portal_runtime_contract.rs"]
mod nous_portal_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/pipeline_send_runtime_contract.rs"]
mod pipeline_send_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/provider_credential_folder_sync_database.rs"]
mod provider_credential_folder_sync_database;
#[path = "consolidated_suites/runtime_and_storage/provider_credential_folder_sync_deletion.rs"]
mod provider_credential_folder_sync_deletion;
#[path = "consolidated_suites/runtime_and_storage/provider_credential_folder_sync_runtime.rs"]
mod provider_credential_folder_sync_runtime;
#[path = "consolidated_suites/runtime_and_storage/provider_credential_snapshot_contract.rs"]
mod provider_credential_snapshot_contract;
#[path = "consolidated_suites/runtime_and_storage/provider_management_deletion.rs"]
mod provider_management_deletion;
#[path = "consolidated_suites/runtime_and_storage/qwen_workspace_runtime_contract.rs"]
mod qwen_workspace_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/realtime_websocket_contract.rs"]
mod realtime_websocket_contract;
#[path = "consolidated_suites/runtime_and_storage/request_body_limits_contract.rs"]
mod request_body_limits_contract;
#[path = "consolidated_suites/runtime_and_storage/request_body_metrics_contract.rs"]
mod request_body_metrics_contract;
#[path = "consolidated_suites/runtime_and_storage/request_client_profiles_runtime_contract.rs"]
mod request_client_profiles_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/router_layer_contract.rs"]
mod router_layer_contract;
#[path = "consolidated_suites/runtime_and_storage/server_storage_authority_contract.rs"]
mod server_storage_authority_contract;
#[path = "consolidated_suites/runtime_and_storage/server_storage_diagnostics_contract.rs"]
mod server_storage_diagnostics_contract;
#[path = "consolidated_suites/runtime_and_storage/server_storage_reconcile_contract.rs"]
mod server_storage_reconcile_contract;
#[path = "consolidated_suites/runtime_and_storage/site_health_group_runtime_contract.rs"]
mod site_health_group_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/site_health_runtime_contract.rs"]
mod site_health_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/sqlx_runtime_contract.rs"]
mod sqlx_runtime_contract;
#[path = "consolidated_suites/runtime_and_storage/stream_observation_limits.rs"]
mod stream_observation_limits;
