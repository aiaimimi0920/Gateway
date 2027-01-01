//! Unified PostgreSQL route authority, relational projection, and safe YAML/PG reconciliation.

pub mod backend;
pub mod bootstrap;
pub mod identity;
pub mod projection;
pub mod projection_matching;
pub mod projection_payloads;
pub mod projection_sql;
pub mod reconcile;
pub mod reconcile_apply;
pub mod reconcile_backup;
pub mod reconcile_match;
pub mod reconcile_models;
pub mod reverse_sync;
pub mod schema;
pub mod sync_worker;

pub use backend::PostgresRouteConfigBackend;
pub use reconcile_apply::{apply_reconciliation, preview_reconciliation, rollback_reconciliation};
pub use reconcile_models::{
    ReconcileConflictPolicy, ReconcileRequest, ReconciliationReport, RollbackResult,
};
pub use schema::{inspect_server_storage_status, ServerAuthorityState, ServerStorageStatus};
