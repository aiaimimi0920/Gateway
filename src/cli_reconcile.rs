//! CLI entrypoint for `gateway reconcile-storage` (status, dry-run diff, apply, and rollback).

use neuro_gateway::db::create_pg_pool;
use neuro_gateway::redis::pool::create_pool;
use neuro_gateway::routing::config::{RouteConfigStore, RouteConfigYaml};
use neuro_gateway::server_storage::{
    apply_reconciliation, inspect_server_storage_status, preview_reconciliation,
    rollback_reconciliation, ReconcileConflictPolicy, ReconcileRequest,
};
use std::collections::HashMap;
use std::path::PathBuf;

enum Action {
    Status,
    DryRun,
    Apply,
    Rollback(String),
}

pub fn maybe_run_reconcile_cli() -> Option<anyhow::Result<i32>> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("reconcile-storage") {
        return None;
    }
    Some(run_cli(&args[2..]))
}

fn run_cli(args: &[String]) -> anyhow::Result<i32> {
    dotenvy::dotenv().ok();
    let mut action = Action::DryRun;
    let mut routes_file: Option<PathBuf> = None;
    let mut conflict_policy = ReconcileConflictPolicy::FailOnAmbiguous;
    let mut provider_overrides: HashMap<String, String> = HashMap::new();
    let mut credential_overrides: HashMap<String, String> = HashMap::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(0);
            }
            "--status" => action = Action::Status,
            "--dry-run" => action = Action::DryRun,
            "--apply" => action = Action::Apply,
            "--rollback" => {
                i += 1;
                let id = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--rollback requires a backup ID"))?;
                action = Action::Rollback(id.clone());
            }
            "--routes-file" => {
                i += 1;
                let path = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--routes-file requires a path"))?;
                routes_file = Some(PathBuf::from(path));
            }
            "--conflict-policy" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--conflict-policy requires a value"))?;
                conflict_policy = match raw.as_str() {
                    "fail" | "fail_on_ambiguous" => ReconcileConflictPolicy::FailOnAmbiguous,
                    "prefer-yaml" | "prefer_yaml_on_static_conflict" => {
                        ReconcileConflictPolicy::PreferYamlOnStaticConflict
                    }
                    "prefer-pg" | "prefer_pg_on_static_conflict" => {
                        ReconcileConflictPolicy::PreferPgOnStaticConflict
                    }
                    other => anyhow::bail!(
                        "Unknown --conflict-policy '{other}' (expected fail|prefer-yaml|prefer-pg)"
                    ),
                };
            }
            "--map-provider" => {
                i += 1;
                let pair = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--map-provider requires ROUTE_ID=PG_ID"))?;
                let (k, v) = pair
                    .split_once('=')
                    .ok_or_else(|| anyhow::anyhow!("--map-provider must be ROUTE_ID=PG_ID"))?;
                provider_overrides.insert(k.to_string(), v.to_string());
            }
            "--map-credential" => {
                i += 1;
                let pair = args.get(i).ok_or_else(|| {
                    anyhow::anyhow!("--map-credential requires PROVIDER/CRED_ID=PG_CRED_ID")
                })?;
                let (k, v) = pair.split_once('=').ok_or_else(|| {
                    anyhow::anyhow!("--map-credential must be PROVIDER/CRED_ID=PG_CRED_ID")
                })?;
                credential_overrides.insert(k.to_string(), v.to_string());
            }
            other => anyhow::bail!("Unknown reconcile-storage option: {other}"),
        }
        i += 1;
    }

    let database_url = std::env::var("GATEWAY_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .map_err(|_| anyhow::anyhow!("GATEWAY_DATABASE_URL or DATABASE_URL must be set"))?;
    let redis_url =
        std::env::var("GATEWAY_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379/0".into());
    let namespace =
        std::env::var("GATEWAY_CONSOLE_REDIS_NAMESPACE").unwrap_or_else(|_| "default".into());
    let routes_path = routes_file.unwrap_or_else(|| {
        PathBuf::from(
            std::env::var("GATEWAY_ROUTES_FILE").unwrap_or_else(|_| "/data/routes.yaml".into()),
        )
    });

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let pg_pool = create_pg_pool(&database_url).await?;
        let redis_pool = create_pool(&redis_url)?;
        match action {
            Action::Status => {
                let status =
                    inspect_server_storage_status(&pg_pool, &namespace, 0, String::new()).await?;
                println!("{}", serde_json::to_string_pretty(&status)?);
                Ok(0)
            }
            Action::Rollback(backup_id) => {
                let result =
                    rollback_reconciliation(&pg_pool, &redis_pool, &namespace, &backup_id).await?;
                println!("{}", serde_json::to_string_pretty(&result)?);
                Ok(0)
            }
            Action::DryRun | Action::Apply => {
                let _ = RouteConfigStore::load_from_yaml(&routes_path).map_err(|error| {
                    anyhow::anyhow!(
                        "Failed to load YAML route file '{}': {error}",
                        routes_path.display()
                    )
                })?;
                let raw_yaml = std::fs::read_to_string(&routes_path).map_err(|error| {
                    anyhow::anyhow!(
                        "Failed to read YAML route file '{}': {error}",
                        routes_path.display()
                    )
                })?;
                let document: RouteConfigYaml =
                    serde_yaml::from_str(&raw_yaml).map_err(|error| {
                        anyhow::anyhow!(
                            "Failed to parse YAML route file '{}': {error}",
                            routes_path.display()
                        )
                    })?;
                let req = ReconcileRequest {
                    source_label: Some(routes_path.display().to_string()),
                    conflict_policy,
                    provider_overrides,
                    credential_overrides,
                };
                let report = if matches!(action, Action::DryRun) {
                    preview_reconciliation(&pg_pool, &namespace, &document, &req).await?
                } else {
                    apply_reconciliation(&pg_pool, &redis_pool, &namespace, &document, &req).await?
                };
                println!("{}", serde_json::to_string_pretty(&report)?);
                Ok(if report.can_apply { 0 } else { 2 })
            }
        }
    })
}

fn print_help() {
    println!(
        "\
Usage: gateway reconcile-storage [OPTIONS]

Safely inspect, migrate, and roll back YAML/PostgreSQL divergence in Server mode.
Never prints secrets or deletes the original YAML file.

Options:
  --status                       Inspect PostgreSQL route authority & migration status
  --dry-run                      Preview provider/credential/capability diff without writing (default)
  --apply                        Apply reconciliation transactionally with pre-migration backup
  --rollback <BACKUP_ID>         Restore pre-migration PostgreSQL snapshot from backup ID
  --routes-file <PATH>           YAML source file (defaults to GATEWAY_ROUTES_FILE)
  --conflict-policy <POLICY>     fail (default) | prefer-yaml | prefer-pg
  --map-provider <SRC=PG_ID>     Disambiguate a provider match explicitly
  --map-credential <P/C=PG_ID>   Disambiguate a credential match explicitly"
    );
}
