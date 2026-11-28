//! Consolidated integration contract suite (auth_and_billing) to reduce redundant binary linking.

#[path = "consolidated_suites/auth_and_billing/access_balance_contract.rs"]
mod access_balance_contract;
#[path = "consolidated_suites/auth_and_billing/access_key_editor_contract.rs"]
mod access_key_editor_contract;
#[path = "consolidated_suites/auth_and_billing/access_key_groups_contract.rs"]
mod access_key_groups_contract;
#[path = "consolidated_suites/auth_and_billing/cash_billing_contract.rs"]
mod cash_billing_contract;
#[path = "consolidated_suites/auth_and_billing/console_key_slots_contract.rs"]
mod console_key_slots_contract;
#[path = "consolidated_suites/auth_and_billing/console_refresh_grant_contract.rs"]
mod console_refresh_grant_contract;
#[path = "consolidated_suites/auth_and_billing/credential_key_reveal_contract.rs"]
mod credential_key_reveal_contract;
#[path = "consolidated_suites/auth_and_billing/internal_management_access_contract.rs"]
mod internal_management_access_contract;
#[path = "consolidated_suites/auth_and_billing/internal_management_routes_contract.rs"]
mod internal_management_routes_contract;
#[path = "consolidated_suites/auth_and_billing/kiro_oauth_runtime_contract.rs"]
mod kiro_oauth_runtime_contract;
#[path = "consolidated_suites/auth_and_billing/phase3_access_reliability_contract.rs"]
mod phase3_access_reliability_contract;
#[path = "consolidated_suites/auth_and_billing/request_fallback_authorization_contract.rs"]
mod request_fallback_authorization_contract;
