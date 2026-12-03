//! Account-group cross-reference diagnostics (whole-pool bindings, disables, and model rules).

use crate::console::document::{encode_pointer_segment, RouteConfigDiagnostics};
use crate::routing::config::AccountGroupYaml;
use std::collections::{HashMap, HashSet};

pub(super) fn validate_account_groups(
    account_groups: &[AccountGroupYaml],
    known_providers: &HashSet<&str>,
    known_accounts: &HashSet<&str>,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    let mut account_group_ids = HashMap::<&str, usize>::new();
    for (group_index, group) in account_groups.iter().enumerate() {
        let group_path = format!("/account_groups/{group_index}");
        let group_id = group.id.trim();
        if group_id.is_empty() {
            diagnostics.push_error(
                "account_group_id_empty",
                format!("{group_path}/id"),
                "account group ID must not be empty",
            );
        } else if let Some(first_index) = account_group_ids.insert(group_id, group_index) {
            diagnostics.push_error(
                "account_group_id_duplicate",
                format!("{group_path}/id"),
                format!(
                    "account group ID '{group_id}' duplicates /account_groups/{first_index}/id"
                ),
            );
        }

        if group.name.trim().is_empty() {
            diagnostics.push_error(
                "account_group_name_empty",
                format!("{group_path}/name"),
                "account group name must not be empty",
            );
        }

        if let Some(multiplier) = group.billing_multiplier {
            if !multiplier.is_finite() || multiplier < 0.0 {
                diagnostics.push_error(
                    "account_group_billing_multiplier_invalid",
                    format!("{group_path}/billing_multiplier"),
                    "account group billing multiplier must be a finite number greater than or equal to 0",
                );
            }
        }

        validate_account_refs(
            &group.provider_credential_ids,
            &format!("{group_path}/provider_credential_ids"),
            "account_group_member",
            "account group member",
            known_accounts,
            diagnostics,
        );
        validate_provider_refs(
            &group.provider_ids,
            &format!("{group_path}/provider_ids"),
            "account_group_provider",
            "account group provider",
            known_providers,
            diagnostics,
        );
        validate_account_refs(
            &group.excluded_credential_ids,
            &format!("{group_path}/excluded_credential_ids"),
            "account_group_excluded_member",
            "account group excluded member",
            known_accounts,
            diagnostics,
        );
        validate_provider_refs(
            &group.disabled_provider_ids,
            &format!("{group_path}/disabled_provider_ids"),
            "account_group_disabled_provider",
            "account group disabled provider",
            known_providers,
            diagnostics,
        );
        validate_account_refs(
            &group.disabled_credential_ids,
            &format!("{group_path}/disabled_credential_ids"),
            "account_group_disabled_member",
            "account group disabled member",
            known_accounts,
            diagnostics,
        );

        let mut seen_disabled_models = HashSet::<&str>::new();
        for (idx, model) in group.disabled_models.iter().enumerate() {
            let trimmed = model.trim();
            let path = format!("{group_path}/disabled_models/{idx}");
            if trimmed.is_empty() {
                diagnostics.push_error(
                    "account_group_disabled_model_empty",
                    path,
                    "account group disabled model must not be empty",
                );
            } else if !seen_disabled_models.insert(trimmed) {
                diagnostics.push_error(
                    "account_group_disabled_model_duplicate",
                    path,
                    format!("account group disabled model '{trimmed}' is duplicated"),
                );
            }
        }

        for (model_key, rule) in &group.model_rules {
            let rule_path = format!(
                "{group_path}/model_rules/{}",
                encode_pointer_segment(model_key)
            );
            if model_key.trim().is_empty() {
                diagnostics.push_error(
                    "account_group_model_rule_key_empty",
                    rule_path.clone(),
                    "account group model rule key must not be empty",
                );
            }
            validate_provider_refs(
                &rule.disabled_provider_ids,
                &format!("{rule_path}/disabled_provider_ids"),
                "account_group_model_rule_provider",
                "account group model rule provider",
                known_providers,
                diagnostics,
            );
            validate_account_refs(
                &rule.disabled_credential_ids,
                &format!("{rule_path}/disabled_credential_ids"),
                "account_group_model_rule_member",
                "account group model rule member",
                known_accounts,
                diagnostics,
            );
        }

        validate_pre_model_mappings(
            &group.pre_model_mappings,
            &format!("{group_path}/pre_model_mappings"),
            diagnostics,
        );
    }
}

fn valid_mapping_model_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && !value.contains('*')
        && !value
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
}

fn validate_pre_model_mappings(
    mappings: &std::collections::BTreeMap<String, String>,
    base_path: &str,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    if mappings.len() > 256 {
        diagnostics.push_error(
            "account_group_pre_model_mapping_limit",
            base_path.to_owned(),
            "account group supports at most 256 pre-model mappings",
        );
    }
    let mut seen_sources = HashSet::<&str>::new();
    for (raw_source, raw_target) in mappings {
        let entry_path = format!("{base_path}/{}", encode_pointer_segment(raw_source));
        let source = raw_source.trim();
        let target = raw_target.trim();
        if !valid_mapping_model_name(source) {
            diagnostics.push_error(
                "account_group_pre_model_mapping_source_invalid",
                entry_path.clone(),
                "pre-model mapping source must be 1-256 non-whitespace characters without wildcards",
            );
            continue;
        }
        if !seen_sources.insert(source) {
            diagnostics.push_error(
                "account_group_pre_model_mapping_duplicate",
                entry_path.clone(),
                format!("pre-model mapping source '{source}' is duplicated"),
            );
        }
        if !valid_mapping_model_name(target) {
            diagnostics.push_error(
                "account_group_pre_model_mapping_target_invalid",
                entry_path,
                "pre-model mapping target must be 1-256 non-whitespace characters without wildcards",
            );
            continue;
        }
        if source == target {
            diagnostics.push_error(
                "account_group_pre_model_mapping_self",
                entry_path,
                format!("pre-model mapping source '{source}' must not map to itself"),
            );
        }
    }
}

fn validate_account_refs(
    ids: &[String],
    base_path: &str,
    code_prefix: &str,
    label: &str,
    known_accounts: &HashSet<&str>,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    let mut seen = HashSet::<&str>::new();
    for (index, raw_id) in ids.iter().enumerate() {
        let item_path = format!("{base_path}/{index}");
        let trimmed = raw_id.trim();
        if trimmed.is_empty() {
            diagnostics.push_error(
                format!("{code_prefix}_empty"),
                item_path,
                format!("{label} ID must not be empty"),
            );
            continue;
        }
        if !seen.insert(trimmed) {
            diagnostics.push_error(
                format!("{code_prefix}_duplicate"),
                item_path.clone(),
                format!("{label} '{trimmed}' is duplicated within the same group"),
            );
        }
        if !known_accounts.contains(trimmed) {
            diagnostics.push_error(
                format!("{code_prefix}_unknown"),
                item_path,
                format!("account group references unknown account '{trimmed}'"),
            );
        }
    }
}

fn validate_provider_refs(
    ids: &[String],
    base_path: &str,
    code_prefix: &str,
    label: &str,
    known_providers: &HashSet<&str>,
    diagnostics: &mut RouteConfigDiagnostics,
) {
    let mut seen = HashSet::<&str>::new();
    for (index, raw_id) in ids.iter().enumerate() {
        let item_path = format!("{base_path}/{index}");
        let trimmed = raw_id.trim();
        if trimmed.is_empty() {
            diagnostics.push_error(
                format!("{code_prefix}_empty"),
                item_path,
                format!("{label} ID must not be empty"),
            );
            continue;
        }
        if !seen.insert(trimmed) {
            diagnostics.push_error(
                format!("{code_prefix}_duplicate"),
                item_path.clone(),
                format!("{label} '{trimmed}' is duplicated within the same group"),
            );
        }
        if !known_providers.contains(trimmed) {
            diagnostics.push_error(
                format!("{code_prefix}_unknown"),
                item_path,
                format!("account group references unknown provider '{trimmed}'"),
            );
        }
    }
}
