//! Secret-free YAML <-> PostgreSQL divergence planner.

use super::identity::{
    payload_has_secret_material, pg_auth_material_digest, pg_payload_expiry,
    resolve_credential_freshness, short_digest, FreshnessDecision,
};
use super::projection::ExplicitIdentityMap;
use super::projection_payloads::{compile_projection, ProjectedCredential, ProjectedProvider};
use super::reconcile_match::{adopt_pg_credential_into_document, match_credential, match_provider};
use super::reconcile_models::{
    load_access_key_visibility, load_links_optional, load_pg_accounts_hydrated,
    load_pg_credentials_hydrated, PgAccountLoaded, PgCredentialLoaded,
};
pub use super::reconcile_models::{
    AccessKeyVisibilitySummary, CredentialDiffEntry, ProviderDiffEntry, ReconcileConflictPolicy,
    ReconcileRequest, ReconciliationCounts, ReconciliationReport, RollbackResult,
};
use crate::db::format_timestamp;
use crate::error::GatewayError;
use crate::routing::config::RouteConfigYaml;
use sqlx::PgConnection;
use std::collections::{BTreeSet, HashMap};
use time::OffsetDateTime;

pub(super) struct PlannedReconciliation {
    pub report: ReconciliationReport,
    pub explicit_map: ExplicitIdentityMap,
    pub merged_document: RouteConfigYaml,
}

pub(super) async fn build_reconciliation_plan(
    pool: &mut PgConnection,
    namespace: &str,
    document: &RouteConfigYaml,
    request: &ReconcileRequest,
    dry_run: bool,
    schema_ready: bool,
) -> Result<PlannedReconciliation, GatewayError> {
    let now = OffsetDateTime::now_utc();
    let compiled = compile_projection(document)?;
    let pg_accounts = load_pg_accounts_hydrated(pool).await?;
    let pg_creds = load_pg_credentials_hydrated(pool).await?;
    let links = load_links_optional(pool, namespace, schema_ready).await?;
    let visibility = load_access_key_visibility(pool).await?;

    let pg_account_map: HashMap<String, &PgAccountLoaded> =
        pg_accounts.iter().map(|a| (a.id.clone(), a)).collect();
    let mut pg_creds_by_account: HashMap<String, Vec<&PgCredentialLoaded>> = HashMap::new();
    for cred in &pg_creds {
        pg_creds_by_account
            .entry(cred.provider_account_id.clone())
            .or_default()
            .push(cred);
    }

    let mut provider_links: HashMap<String, String> = HashMap::new();
    let mut cred_links: HashMap<(String, String), String> = HashMap::new();
    for link in links {
        if link.entity_kind == "provider" {
            provider_links.insert(link.route_provider_id, link.pg_account_id);
        } else if let Some(pg_cid) = link.pg_credential_id {
            cred_links.insert((link.route_provider_id, link.route_credential_id), pg_cid);
        }
    }

    let mut explicit_map = ExplicitIdentityMap::default();
    let mut merged_document = document.clone();
    let mut provider_diffs = Vec::with_capacity(compiled.providers.len());
    let mut cred_diffs = Vec::new();
    let mut matched_pg_account_ids = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut counts = ReconciliationCounts {
        yaml_providers: compiled.providers.len(),
        yaml_credentials: compiled.providers.iter().map(|p| p.credentials.len()).sum(),
        yaml_model_routes: document.model_routes.len(),
        yaml_aliases: document.aliases.len(),
        pg_accounts_before: pg_accounts.len(),
        pg_credentials_before: pg_creds.len(),
        pg_only_accounts_preserved: 0,
        providers_matched: 0,
        providers_to_create: 0,
        credentials_in_sync: 0,
        credentials_promote_yaml: 0,
        credentials_keep_pg: 0,
        credentials_to_create: 0,
        blocking_conflicts: 0,
        capabilities_projected: compiled
            .providers
            .iter()
            .map(|p| p.capabilities.len())
            .sum(),
    };

    for provider in &compiled.providers {
        let (matched_id, match_method, ambiguous) = match_provider(
            provider,
            &provider_links,
            &pg_account_map,
            &pg_creds_by_account,
            &request.provider_overrides,
        );
        if !ambiguous.is_empty() {
            counts.blocking_conflicts += 1;
            warnings.push(format!(
                "Provider '{}' matches multiple PostgreSQL accounts {:?}; pass providerOverrides to disambiguate",
                provider.route_provider_id, ambiguous
            ));
            provider_diffs.push(ProviderDiffEntry {
                route_provider_id: provider.route_provider_id.clone(),
                label: provider.label.clone(),
                adapter: provider.adapter.clone(),
                action: "blocked_ambiguous_provider".to_string(),
                pg_account_id: None,
                match_method,
                status: provider.status.clone(),
                yaml_credential_count: provider.credentials.len(),
                yaml_capability_count: provider.capabilities.len(),
                ambiguous_pg_candidates: ambiguous,
            });
            continue;
        }

        let action = if let Some(ref pg_id) = matched_id {
            counts.providers_matched += 1;
            if !matched_pg_account_ids.insert(pg_id.clone())
                || provider_links
                    .iter()
                    .any(|(route, target)| target == pg_id && route != &provider.route_provider_id)
            {
                counts.blocking_conflicts += 1;
                warnings.push(format!(
                    "PostgreSQL account '{}' is already mapped to another provider",
                    pg_id
                ));
            }
            explicit_map
                .provider_id_to_pg_account_id
                .insert(provider.route_provider_id.clone(), pg_id.clone());
            "update_matched_pg"
        } else {
            counts.providers_to_create += 1;
            "create_in_pg"
        };

        provider_diffs.push(ProviderDiffEntry {
            route_provider_id: provider.route_provider_id.clone(),
            label: provider.label.clone(),
            adapter: provider.adapter.clone(),
            action: action.to_string(),
            pg_account_id: matched_id.clone(),
            match_method,
            status: provider.status.clone(),
            yaml_credential_count: provider.credentials.len(),
            yaml_capability_count: provider.capabilities.len(),
            ambiguous_pg_candidates: Vec::new(),
        });

        let account_pg_creds = matched_id
            .as_deref()
            .and_then(|id| pg_creds_by_account.get(id))
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        for cred in &provider.credentials {
            plan_credential(
                now,
                provider,
                cred,
                matched_id.as_deref(),
                &cred_links,
                account_pg_creds,
                request,
                &mut explicit_map,
                &mut merged_document,
                &mut counts,
                &mut cred_diffs,
                &mut warnings,
            );
        }
    }

    // Reconciliation is not a deletion API. An incomplete YAML export must
    // not silently archive a linked account or credential still in service.
    if schema_ready {
        let missing: bool = sqlx::query_scalar(
            r#"SELECT EXISTS (
                SELECT 1 FROM gateway_route_config_identity_links l
                JOIN gateway_provider_accounts a ON a.id = l.pg_account_id AND a.archived_at IS NULL
                LEFT JOIN gateway_provider_credentials c ON c.id = l.pg_credential_id
                WHERE l.namespace = $1 AND (
                    (l.entity_kind = 'provider' AND NOT (l.pg_account_id = ANY($2))) OR
                    (l.entity_kind = 'credential' AND c.archived_at IS NULL AND NOT (l.pg_credential_id = ANY($3)))
                )
            )"#,
        ).bind(namespace)
          .bind(matched_pg_account_ids.iter().map(String::as_str).collect::<Vec<_>>())
          .bind(explicit_map.credential_key_to_pg_credential_id.values().map(String::as_str).collect::<Vec<_>>())
          .fetch_one(&mut *pool).await.map_err(crate::db::map_db_error)?;
        if missing {
            counts.blocking_conflicts += 1;
            warnings.push("Reconciliation would remove or remap an existing identity; use the route editor for removals".into());
        }
    }
    for (route, target) in &request.provider_overrides {
        if explicit_map.provider_id_to_pg_account_id.get(route) != Some(target) {
            counts.blocking_conflicts += 1;
            warnings.push(format!("Invalid provider override for '{}'", route));
        }
    }
    let mut matched_credentials = BTreeSet::new();
    let mut matched_paths = HashMap::new();
    for (key, target) in &explicit_map.credential_key_to_pg_credential_id {
        matched_paths.insert(format!("{}/{}", key.0, key.1), target);
        if !matched_credentials.insert(target)
            || cred_links
                .iter()
                .any(|(route, id)| id == target && route != key)
        {
            counts.blocking_conflicts += 1;
            warnings.push(format!(
                "PostgreSQL credential '{}' is already mapped to another credential",
                target
            ));
        }
    }
    for (route, target) in &request.credential_overrides {
        if matched_paths.get(route).copied() != Some(target) {
            counts.blocking_conflicts += 1;
            warnings.push(format!("Invalid credential override for '{}'", route));
        }
    }
    let pg_only_account_ids: Vec<String> = pg_accounts
        .iter()
        .filter(|a| !matched_pg_account_ids.contains(&a.id))
        .map(|a| a.id.clone())
        .collect();
    counts.pg_only_accounts_preserved = pg_only_account_ids.len();

    let report = ReconciliationReport {
        dry_run,
        namespace: namespace.to_string(),
        source_label: request
            .source_label
            .clone()
            .unwrap_or_else(|| "routes.yaml".to_string()),
        conflict_policy: request.conflict_policy,
        can_apply: counts.blocking_conflicts == 0,
        already_in_sync: false,
        backup_id: None,
        resulting_revision_id: None,
        bundle_permissions_expanded: false,
        counts,
        providers: provider_diffs,
        credentials: cred_diffs,
        pg_only_account_ids,
        access_key_visibility: visibility,
        warnings,
    };

    Ok(PlannedReconciliation {
        report,
        explicit_map,
        merged_document,
    })
}

#[allow(clippy::too_many_arguments)]
fn plan_credential(
    now: OffsetDateTime,
    provider: &ProjectedProvider,
    cred: &ProjectedCredential,
    matched_account_id: Option<&str>,
    cred_links: &HashMap<(String, String), String>,
    account_pg_creds: &[&PgCredentialLoaded],
    request: &ReconcileRequest,
    explicit_map: &mut ExplicitIdentityMap,
    merged_document: &mut RouteConfigYaml,
    counts: &mut ReconciliationCounts,
    cred_diffs: &mut Vec<CredentialDiffEntry>,
    warnings: &mut Vec<String>,
) {
    let override_key = format!(
        "{}/{}",
        provider.route_provider_id, cred.route_credential_id
    );
    let (matched_cred, cred_method, cred_ambiguous) = match_credential(
        &provider.route_provider_id,
        cred,
        cred_links,
        account_pg_creds,
        request.credential_overrides.get(&override_key),
    );
    if !cred_ambiguous.is_empty() {
        counts.blocking_conflicts += 1;
        warnings.push(format!(
            "Credential '{}' matches multiple PostgreSQL rows {:?}; pass credentialOverrides to disambiguate",
            override_key, cred_ambiguous
        ));
        cred_diffs.push(CredentialDiffEntry {
            route_provider_id: provider.route_provider_id.clone(),
            route_credential_id: cred.route_credential_id.clone(),
            pg_account_id: matched_account_id.map(str::to_string),
            pg_credential_id: None,
            match_method: cred_method,
            stable_identity_key: cred.stable_identity_key.clone(),
            freshness: FreshnessDecision::AmbiguousConflict,
            action: "blocked_ambiguous_credential".to_string(),
            yaml_digest: short_digest(&cred.auth_material_digest),
            pg_digest: None,
            yaml_expires_at: cred.token_expires_at.map(format_timestamp),
            pg_expires_at: None,
            pg_status: None,
            pg_had_auth_error: false,
            ambiguous_pg_candidates: cred_ambiguous,
        });
        return;
    }

    let Some(pg_cred) = matched_cred else {
        counts.credentials_to_create += 1;
        cred_diffs.push(CredentialDiffEntry {
            route_provider_id: provider.route_provider_id.clone(),
            route_credential_id: cred.route_credential_id.clone(),
            pg_account_id: matched_account_id.map(str::to_string),
            pg_credential_id: None,
            match_method: "new".to_string(),
            stable_identity_key: cred.stable_identity_key.clone(),
            freshness: FreshnessDecision::PromoteYamlNonEmpty,
            action: "create_in_pg".to_string(),
            yaml_digest: short_digest(&cred.auth_material_digest),
            pg_digest: None,
            yaml_expires_at: cred.token_expires_at.map(format_timestamp),
            pg_expires_at: None,
            pg_status: None,
            pg_had_auth_error: false,
            ambiguous_pg_candidates: Vec::new(),
        });
        return;
    };

    explicit_map.credential_key_to_pg_credential_id.insert(
        (
            provider.route_provider_id.clone(),
            cred.route_credential_id.clone(),
        ),
        pg_cred.id.clone(),
    );
    let pg_digest = pg_auth_material_digest(&pg_cred.payload);
    let pg_expiry = pg_payload_expiry(&pg_cred.payload);
    let decision = resolve_credential_freshness(
        now,
        &cred.auth_material_digest,
        &pg_digest,
        payload_has_secret_material(&cred.payload),
        payload_has_secret_material(&pg_cred.payload),
        cred.token_expires_at,
        pg_expiry,
        pg_cred.last_error.as_deref(),
    );
    let resolved_action = match decision {
        FreshnessDecision::InSync => {
            counts.credentials_in_sync += 1;
            "in_sync"
        }
        FreshnessDecision::PromoteYamlNonEmpty
        | FreshnessDecision::PromoteYamlValidOverExpiredPg
        | FreshnessDecision::PromoteYamlNewerExpiry
        | FreshnessDecision::PromoteYamlOverPgAuthFailure => {
            counts.credentials_promote_yaml += 1;
            "promote_yaml_to_pg"
        }
        FreshnessDecision::KeepPgNonEmpty
        | FreshnessDecision::KeepPgValidOverExpiredYaml
        | FreshnessDecision::KeepPgNewerExpiry => {
            counts.credentials_keep_pg += 1;
            adopt_pg_credential_into_document(
                merged_document,
                &provider.route_provider_id,
                &cred.route_credential_id,
                &pg_cred.payload,
            );
            "keep_pg_and_sync_document"
        }
        FreshnessDecision::AmbiguousConflict => match request.conflict_policy {
            ReconcileConflictPolicy::FailOnAmbiguous => {
                counts.blocking_conflicts += 1;
                warnings.push(format!(
                    "Credential '{}' differs between YAML ({}) and PostgreSQL ({}) without decisive expiry evidence",
                    override_key,
                    short_digest(&cred.auth_material_digest),
                    short_digest(&pg_digest)
                ));
                "blocked_conflict"
            }
            ReconcileConflictPolicy::PreferYamlOnStaticConflict => {
                counts.credentials_promote_yaml += 1;
                "promote_yaml_policy"
            }
            ReconcileConflictPolicy::PreferPgOnStaticConflict => {
                counts.credentials_keep_pg += 1;
                adopt_pg_credential_into_document(
                    merged_document,
                    &provider.route_provider_id,
                    &cred.route_credential_id,
                    &pg_cred.payload,
                );
                "keep_pg_policy"
            }
        },
    };

    cred_diffs.push(CredentialDiffEntry {
        route_provider_id: provider.route_provider_id.clone(),
        route_credential_id: cred.route_credential_id.clone(),
        pg_account_id: matched_account_id.map(str::to_string),
        pg_credential_id: Some(pg_cred.id.clone()),
        match_method: cred_method,
        stable_identity_key: cred.stable_identity_key.clone(),
        freshness: decision,
        action: resolved_action.to_string(),
        yaml_digest: short_digest(&cred.auth_material_digest),
        pg_digest: Some(short_digest(&pg_digest)),
        yaml_expires_at: cred.token_expires_at.map(format_timestamp),
        pg_expires_at: pg_expiry.map(format_timestamp),
        pg_status: Some(pg_cred.status.clone()),
        pg_had_auth_error: super::identity::pg_last_error_is_auth_failure(
            pg_cred.last_error.as_deref(),
        ),
        ambiguous_pg_candidates: Vec::new(),
    });
}
