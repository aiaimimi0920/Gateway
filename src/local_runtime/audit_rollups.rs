//! Derived, transactionally maintained aggregates. Every writer (including older binaries)
//! runs the same SQLite triggers; no user_version bump or source-row rewrite is needed.
use sqlx::{Executor, Sqlite, Transaction};

const MARKER: &str = "audit_rollups_v1";
const VERSION: &str = "3";
const TABLES: &str = "
CREATE TABLE IF NOT EXISTS local_runtime_metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS local_audit_rollups(
 raw_provider_id TEXT NOT NULL, credential_ref TEXT NOT NULL, model TEXT NOT NULL,
 request_count INTEGER NOT NULL, success_count INTEGER NOT NULL,
 prompt_tokens INTEGER NOT NULL, completion_tokens INTEGER NOT NULL,
 total_tokens INTEGER NOT NULL, cached_tokens INTEGER NOT NULL, last_request TEXT NOT NULL,
 PRIMARY KEY(raw_provider_id,credential_ref,model)) WITHOUT ROWID;";

// All substitutions are fixed SQL fragments, never request data. Share projection expressions
// across insert, subtract, backfill, and the indexed newest-survivor lookup.
const PROVIDER: &str = "CAST(json_extract(payload,'$.providerAccountId') AS TEXT)";
const CREDENTIAL: &str = "CASE WHEN json_type(payload,'$.routeTrace.realCredentialRef')='text'
 THEN trim(json_extract(payload,'$.routeTrace.realCredentialRef')) ELSE '' END";
const MODEL: &str = "coalesce(nullif(trim(json_extract(payload,'$.resolvedModel')),''),
 nullif(trim(json_extract(payload,'$.requestedModel')),''),
 nullif(trim(json_extract(payload,'$.modelAlias')),''),'unknown')";
const FIELDS: [&str; 5] = [
    "promptTokens",
    "completionTokens",
    "totalTokens",
    "cacheReadInputTokens",
    "cacheCreationInputTokens",
];
const COUNTERS: [&str; 6] = [
    "request_count",
    "success_count",
    "prompt_tokens",
    "completion_tokens",
    "total_tokens",
    "cached_tokens",
];

/// Non-DTO historical inputs need SQLite's original SUM coercion/grouping (or its original
/// decode error). A sparse index makes the existence check cheap in ordinary databases.
pub(crate) fn exceptional_cost_predicate() -> String {
    let mut terms = vec!["json_type(payload,'$.providerAccountId') <> 'text'".to_string()];
    for field in FIELDS {
        let value = format!("json_extract(payload,'$.{field}')");
        terms.push(format!("(typeof({value}) NOT IN ('integer','null') OR {value} NOT BETWEEN -2147483648 AND 2147483647)"));
    }
    format!(
        "json_extract(payload,'$.providerAccountId') IS NOT NULL AND ({})",
        terms.join(" OR ")
    )
}

fn schema_sql() -> String {
    let keys = format!("{PROVIDER},{CREDENTIAL},{MODEL}");
    let nums = FIELDS.map(|field| {
        let v = format!("json_extract(payload,'$.{field}')");
        format!("CASE WHEN typeof({v})='integer' AND {v} BETWEEN -2147483648 AND 2147483647 THEN {v} END")
    });
    let [p, c, t, r, w] = nums;
    let values = [
        "1".into(),
        "(status='completed')".into(),
        format!("coalesce({p},0)"),
        format!("coalesce({c},0)"),
        format!("coalesce({t},coalesce({p},0)+coalesce({c},0))"),
        format!("coalesce({r},0)+coalesce({w},0)"),
    ];
    let qualify = |s: &str, prefix: &str| {
        s.replace("payload", &format!("{prefix}.payload"))
            .replace("(status=", &format!("({prefix}.status="))
    };
    let columns = COUNTERS.join(",");
    let sums = values
        .iter()
        .map(|v| format!("sum({v})"))
        .collect::<Vec<_>>()
        .join(",");
    let increment = COUNTERS
        .iter()
        .map(|col| format!("{col}={col}+excluded.{col}"))
        .collect::<Vec<_>>()
        .join(",");
    let decrement = COUNTERS
        .iter()
        .zip(&values)
        .map(|(col, v)| format!("{col}={col}-({})", qualify(v, "OLD")))
        .collect::<Vec<_>>()
        .join(",");
    let new_keys = qualify(&keys, "NEW");
    let old_keys = qualify(&keys, "OLD");
    let new_values = qualify(&values.join(","), "NEW");
    let source = "request_audits";
    let dest = "local_audit_rollups";
    let pk = "raw_provider_id,credential_ref,model";
    let insert = format!("INSERT INTO {dest}({pk},{columns},last_request)
        SELECT {new_keys},{new_values},NEW.created WHERE {} IS NOT NULL
        ON CONFLICT({pk}) DO UPDATE SET {increment}, last_request=max(last_request,excluded.last_request);",qualify(PROVIDER,"NEW"));
    let bucket = format!("({pk})=({old_keys})");
    let remove = format!(
        "UPDATE {dest} SET {decrement} WHERE {bucket};
        DELETE FROM {dest} WHERE {bucket} AND request_count=0;"
    );
    let latest = format!(
        "UPDATE {dest} SET last_request=(SELECT max(created) FROM {source}
        WHERE ({keys})=({old_keys})) WHERE {bucket} AND last_request=OLD.created"
    );
    let unusual = exceptional_cost_predicate();
    let delta = COUNTERS
        .iter()
        .zip(&values)
        .skip(1)
        .map(|(col, v)| {
            format!(
                "{col}={col}+(({})-({}))",
                qualify(v, "NEW"),
                qualify(v, "OLD")
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let old = qualify(PROVIDER, "OLD");
    let new = qualify(PROVIDER, "NEW");
    let fast = format!("({old_keys}) IS ({new_keys}) AND NEW.created>=OLD.created");
    // A v2 binary reinstalls its three triggers on downgrade but cannot name our two
    // extra triggers. Disable them when that binary publishes its own schema marker.
    let active = format!(
        "EXISTS(SELECT 1 FROM local_runtime_metadata WHERE key='{MARKER}' AND value='{VERSION}')"
    );
    format!("DROP TRIGGER IF EXISTS audit_rollups_ai; DROP TRIGGER IF EXISTS audit_rollups_ad;
        DROP TRIGGER IF EXISTS audit_rollups_au;
        DROP TRIGGER IF EXISTS audit_rollups_route; DROP TRIGGER IF EXISTS audit_rollups_delta;
        CREATE INDEX IF NOT EXISTS audit_rollup_latest_v2 ON {source}({keys},created DESC);
        CREATE INDEX IF NOT EXISTS audit_cost_exception_v2 ON {source}(id) WHERE {unusual};
        DELETE FROM {dest};
        INSERT INTO {dest}({pk},{columns},last_request) SELECT {keys},{sums},max(created)
        FROM {source} WHERE {PROVIDER} IS NOT NULL GROUP BY {keys};
        CREATE TRIGGER audit_rollups_ai AFTER INSERT ON {source} BEGIN {insert} END;
        CREATE TRIGGER audit_rollups_ad AFTER DELETE ON {source} BEGIN {remove} {latest}; END;
        CREATE TRIGGER audit_rollups_route AFTER UPDATE OF payload,status,created ON {source}
        WHEN {old} IS NULL AND {new} IS NOT NULL AND {active} BEGIN {insert} END;
        CREATE TRIGGER audit_rollups_delta AFTER UPDATE OF payload,status,created ON {source}
        WHEN {old} IS NOT NULL AND ({fast}) AND {active} BEGIN UPDATE {dest} SET {delta},
        last_request=max(last_request,NEW.created) WHERE {bucket}; END;
        CREATE TRIGGER audit_rollups_au AFTER UPDATE OF payload,status,created ON {source}
        WHEN {old} IS NOT NULL AND NOT ({fast}) BEGIN
        {insert} {remove} {latest} AND (({old_keys}) IS NOT ({new_keys}) OR NEW.created<OLD.created); END;")
}

pub(super) async fn initialize(tx: &mut Transaction<'_, Sqlite>) -> Result<(), sqlx::Error> {
    tx.as_mut().execute(sqlx::raw_sql(TABLES)).await?;
    // Inspect BEFORE installing triggers: even a token-only UPDATE during a missing-trigger
    // interval must force a rebuild, whether or not request/status counts changed.
    let intact: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM local_runtime_metadata WHERE key=? AND value=?)
        AND 5=(SELECT count(*) FROM sqlite_schema WHERE type='trigger' AND tbl_name='request_audits'
               AND name IN ('audit_rollups_ai','audit_rollups_ad','audit_rollups_au','audit_rollups_route','audit_rollups_delta'))
        AND 2=(SELECT count(*) FROM sqlite_schema WHERE type='index' AND tbl_name='request_audits'
               AND name IN ('audit_cost_exception_v2','audit_rollup_latest_v2'))
        AND (SELECT coalesce(sum(request_count),0) FROM local_audit_rollups)=
            (SELECT count(*) FROM request_audits WHERE json_extract(payload,'$.providerAccountId') IS NOT NULL)")
        .bind(MARKER).bind(VERSION).fetch_one(&mut **tx).await?;
    if !intact {
        // The trigger DDL is assembled exclusively from internal schema constants.
        tx.as_mut()
            .execute(sqlx::raw_sql(sqlx::AssertSqlSafe(schema_sql())))
            .await?;
        sqlx::query("INSERT INTO local_runtime_metadata(key,value) VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
            .bind(MARKER).bind(VERSION).execute(&mut **tx).await?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "audit_rollups_tests.rs"]
mod tests;
