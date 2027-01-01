--
-- Additive PostgreSQL server-mode route authority & identity reconciliation schema.
--
-- Establishes PostgreSQL as the single durable authority for Server-mode route
-- configuration, immutable revision history, stable provider/credential identity
-- links to `gateway_provider_accounts` / `gateway_provider_credentials`, and
-- pre-migration rollback snapshots.
--
-- Idempotent and additive: review and apply transactionally before upgrading
-- an existing PostgreSQL deployment. Gateway startup does not execute DDL.
-- Keep these tables in place on binary rollback.
--

CREATE TABLE IF NOT EXISTS public.gateway_route_config_state (
  namespace text PRIMARY KEY,
  active_revision_id text NOT NULL,
  sequence bigint NOT NULL,
  parent_revision_id text,
  actor text NOT NULL,
  message text,
  document_json jsonb NOT NULL,
  metadata_json jsonb NOT NULL,
  document_digest text NOT NULL,
  yaml_digest text NOT NULL,
  updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS public.gateway_route_config_revisions (
  namespace text NOT NULL,
  revision_id text NOT NULL,
  sequence bigint NOT NULL,
  parent_revision_id text,
  actor text NOT NULL,
  message text,
  document_json jsonb NOT NULL,
  metadata_json jsonb NOT NULL,
  document_digest text NOT NULL,
  yaml_digest text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (namespace, revision_id)
);

CREATE INDEX IF NOT EXISTS gateway_route_config_revisions_ns_seq_idx
  ON public.gateway_route_config_revisions (namespace, sequence DESC);

CREATE TABLE IF NOT EXISTS public.gateway_route_config_identity_links (
  namespace text NOT NULL,
  entity_kind text NOT NULL CHECK (entity_kind IN ('provider', 'credential')),
  route_provider_id text NOT NULL,
  route_credential_id text NOT NULL DEFAULT '',
  stable_identity_key text,
  pg_account_id text NOT NULL,
  pg_credential_id text,
  credential_version bigint NOT NULL DEFAULT 1,
  auth_material_digest text,
  token_expires_at timestamptz,
  updated_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (namespace, entity_kind, route_provider_id, route_credential_id)
);

CREATE INDEX IF NOT EXISTS gateway_route_config_identity_links_pg_account_idx
  ON public.gateway_route_config_identity_links (namespace, pg_account_id);

CREATE UNIQUE INDEX IF NOT EXISTS gateway_route_config_identity_links_pg_cred_uidx
  ON public.gateway_route_config_identity_links (namespace, pg_credential_id)
  WHERE pg_credential_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS gateway_route_config_identity_links_stable_idx
  ON public.gateway_route_config_identity_links (namespace, pg_account_id, stable_identity_key)
  WHERE stable_identity_key IS NOT NULL;

CREATE TABLE IF NOT EXISTS public.gateway_route_config_migration_backups (
  id text PRIMARY KEY,
  namespace text NOT NULL,
  source_label text NOT NULL,
  status text NOT NULL DEFAULT 'created' CHECK (status IN ('created', 'applied', 'rolled_back')),
  summary_json jsonb NOT NULL,
  snapshot_json jsonb NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  applied_at timestamptz,
  rolled_back_at timestamptz
);

CREATE INDEX IF NOT EXISTS gateway_route_config_migration_backups_ns_created_idx
  ON public.gateway_route_config_migration_backups (namespace, created_at DESC);
