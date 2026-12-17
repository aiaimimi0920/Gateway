//! Local direct-route authorization; restrictions are checked again before selection.
use super::*;
use crate::auth::{adapter::AuthRequest, session::AuthenticatedSession};
use crate::routing::candidate::RouteCandidate;
use serde::Deserialize;

mod cursor;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Restrictions {
    scope: Option<Vec<String>>,
    scopes: Option<Vec<String>>,
    models: Option<Vec<String>>,
    provider_ids: Option<Vec<String>>,
    account_group_ids: Option<Vec<String>>,
    routing_order: Option<crate::routing::smart::Order>,
}

fn restrictions(key: Option<&serde_json::Value>) -> Result<Restrictions, GatewayError> {
    let parsed: Restrictions = match key {
        None | Some(serde_json::Value::Null) => Restrictions::default(),
        Some(value) => serde_json::from_value(value.clone()).map_err(|_| {
            GatewayError::bad_request(
                "Local key metadata supports scope/scopes, models, providerIds and accountGroupIds string arrays",
            )
        })?,
    };
    if parsed.scope.is_some() && parsed.scopes.is_some() {
        return Err(GatewayError::bad_request("Use either scope or scopes"));
    }
    for values in [
        &parsed.scope,
        &parsed.scopes,
        &parsed.models,
        &parsed.provider_ids,
        &parsed.account_group_ids,
    ]
    .into_iter()
    .flatten()
    {
        if values.len() > 128
            || values
                .iter()
                .any(|value| value.trim().is_empty() || value.len() > 256)
        {
            return Err(GatewayError::bad_request(
                "Invalid local key restriction list",
            ));
        }
    }
    Ok(parsed)
}

pub(super) fn validate_input(input: &UpsertAccessKeyInput) -> Result<(), GatewayError> {
    for value in [
        &input.owner_id,
        &input.resolved_project_id,
        &input.resolved_tenant_id,
        &input.display_name,
    ] {
        if value.trim().is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
            return Err(GatewayError::bad_request(
                "Key identity and display name must contain 1-256 characters",
            ));
        }
    }
    if !matches!(
        input.owner_type.trim(),
        "user" | "tenant" | "project" | "platform"
    ) {
        return Err(GatewayError::bad_request("Invalid access key owner type"));
    }
    if !matches!(input.key_kind.trim(), "user" | "normal") || !input.bundle_ids.is_empty() {
        return Err(GatewayError::bad_request("Local keys use normal route access; server bundles and aggregate keys require server storage"));
    }
    let prefix = input.public_key_prefix.trim();
    if prefix.is_empty()
        || prefix.len() > 32
        || !prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(GatewayError::bad_request("Invalid public key prefix"));
    }
    if let Some(value) = &input.expires_at {
        time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
            .map_err(|_| GatewayError::bad_request("expiresAt must be an RFC3339 timestamp"))?;
    }
    restrictions(input.metadata.as_ref())?;
    crate::access_key_groups::group_ids(input.metadata.as_ref())?;
    Ok(())
}

pub(in crate::local_runtime) fn ensure_active(
    key: &GatewayAccessKeyView,
) -> Result<(), GatewayError> {
    if key.status != "active" || key.revoked_at.is_some() {
        return Err(GatewayError::unauthorized("Access key is revoked"));
    }
    if let Some(value) = &key.expires_at {
        let expiry =
            time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
                .map_err(|_| GatewayError::unauthorized("Invalid access key expiry"))?;
        if expiry <= time::OffsetDateTime::now_utc() {
            return Err(GatewayError::unauthorized("Access key has expired"));
        }
    }
    Ok(())
}

impl LocalRuntime {
    pub(crate) async fn routing_order(
        &self,
        id: &str,
    ) -> Result<Option<crate::routing::smart::Order>, GatewayError> {
        let mut tx = self.read_pool.begin().await.map_err(storage_error)?;
        let key = read(&mut tx, id).await?;
        ensure_active(&key)?;
        let order = restrictions(key.metadata.as_ref())?.routing_order;
        tx.commit().await.map_err(storage_error)?;
        Ok(order)
    }
    pub async fn local_access_models(
        &self,
        id: &str,
        routes: &crate::routing::config::RouteConfigStore,
    ) -> Result<Vec<crate::routing::config::ModelInfo>, GatewayError> {
        self.local_access_models_admitted(id, routes, &|_, _, _| true)
            .await
    }

    pub(crate) async fn local_access_models_admitted(
        &self,
        id: &str,
        routes: &crate::routing::config::RouteConfigStore,
        admit: &(dyn Fn(&str, &str, &str) -> bool + Sync),
    ) -> Result<Vec<crate::routing::config::ModelInfo>, GatewayError> {
        let snapshot = routes.snapshot();
        self.local_access_models_admitted_for_snapshot(id, &snapshot, admit)
            .await
    }

    pub(crate) async fn local_access_models_admitted_for_snapshot(
        &self,
        id: &str,
        snapshot: &crate::routing::config::RouteConfigSnapshot,
        admit: &(dyn Fn(&str, &str, &str) -> bool + Sync),
    ) -> Result<Vec<crate::routing::config::ModelInfo>, GatewayError> {
        let (models, _, _) = self
            .local_access_models_and_scope_for_snapshot(id, snapshot, admit)
            .await?;
        Ok(models)
    }

    pub(crate) async fn local_access_models_and_scope_for_snapshot(
        &self,
        id: &str,
        snapshot: &crate::routing::config::RouteConfigSnapshot,
        admit: &(dyn Fn(&str, &str, &str) -> bool + Sync),
    ) -> Result<
        (
            Vec<crate::routing::config::ModelInfo>,
            Option<crate::routing::config::RouteAccountGroupConstraint>,
            Option<Vec<String>>,
        ),
        GatewayError,
    > {
        let mut tx = self.read_pool.begin().await.map_err(storage_error)?;
        let key = read(&mut tx, id).await?;
        ensure_active(&key)?;
        let mut policy = restrictions(key.metadata.as_ref())?;
        policy.provider_ids =
            super::super::provider_identity::expand_restrictions(&mut tx, policy.provider_ids)
                .await?;
        tx.commit().await.map_err(storage_error)?;
        let groups = crate::access_key_groups::group_ids(key.metadata.as_ref())?
            .map(|ids| snapshot.access_key_group_constraint(&ids));
        let base_models = if groups.is_some() {
            snapshot.model_inventory_for_admission()
        } else {
            snapshot.list_models()
        };
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::with_capacity(base_models.len());
        for model in base_models {
            let candidates = match &policy.models {
                // Literal model grants must not be silently broadened to a new public ID,
                // while multiple granted native spellings in the same pool must all stay visible.
                Some(allowed) => snapshot.permitted_pool_ids(&model.id, allowed),
                None => vec![model.id.clone()],
            };
            for candidate_id in candidates {
                if seen.contains(&candidate_id) {
                    continue;
                }
                if snapshot.has_admitted_candidate(
                    &candidate_id,
                    groups.as_ref(),
                    policy.provider_ids.as_deref(),
                    admit,
                ) {
                    seen.insert(candidate_id.clone());
                    let mut entry = model.clone();
                    entry.id = candidate_id;
                    out.push(entry);
                }
            }
        }
        Ok((out, groups, policy.provider_ids))
    }

    pub async fn authenticate_access_key(
        &self,
        request: &AuthRequest,
    ) -> Result<Option<AuthenticatedSession>, GatewayError> {
        let Some(token) = request.credential().filter(|value| value.len() <= 512) else {
            return Ok(None);
        };
        let payload: Option<(String, bool)> =
            sqlx::query_as("SELECT payload,EXISTS(SELECT 1 FROM local_access_key_secrets s WHERE s.key_id=k.id) FROM local_access_keys k WHERE token_hash IN (?,?)")
                .bind(digest(token))
                .bind(self.key_secrets.0.imported_access_key_index(token))
                .fetch_optional(&self.read_pool)
                .await
                .map_err(storage_error)?;
        let Some((payload, has_secret)) = payload else {
            return Ok(None);
        };
        let key = decode(&payload)?;
        ensure_active(&key)?;
        let scopes = crate::db::scope_list_from_metadata(key.metadata.as_ref());
        let endpoint = endpoint_scope(request);
        if !scopes
            .iter()
            .any(|scope| scope == "relay" || scope == &endpoint)
        {
            return Err(denied("Access key does not allow this endpoint"));
        }
        // Hash-only legacy keys become copyable after a verified use, without rotation.
        // Failure must not break authentication of an otherwise valid existing key.
        if !has_secret {
            if let Err(error) = self.capture_access_key_secret(&key.id, token).await {
                tracing::warn!(code = ?error.code, "Could not retain a managed copy of the legacy access key");
            }
        }
        // A JSON field update cannot overwrite a concurrent revocation/rotation.
        // Always persist immediately on first use (`last_used_at.is_none()`) or key edits,
        // while throttling burst SQLite write-lock commits within a 60s window.
        if should_write_last_used(&self.owner, &key) {
            sqlx::query(
                "UPDATE local_access_keys SET payload = json_set(payload, '$.lastUsedAt', ?) WHERE id = ?",
            )
            .bind(now())
            .bind(&key.id)
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
            note_last_used_written(&self.owner, &key.id, &key.updated_at);
        }
        Ok(Some(AuthenticatedSession {
            project_id: key.resolved_project_id,
            tenant_id: key.resolved_tenant_id,
            user_id: None,
            credential_ref: None,
            scopes,
            api_key_id: None,
            user_credential_id: None,
            access_key_id: Some(key.id),
            access_key_kind: Some("normal".into()),
        }))
    }

    pub async fn authorize_local_candidates(
        &self,
        id: &str,
        model: Option<&str>,
        candidates: &mut Vec<RouteCandidate>,
    ) -> Result<(), GatewayError> {
        self.authorize_local_candidates_with_fallback_authorization(id, model, candidates)
            .await
            .map(|_| ())
    }

    /// Return explicit IDs and only their declared identity aliases from the key transaction.
    pub async fn authorize_local_candidates_with_fallback_authorization(
        &self,
        id: &str,
        model: Option<&str>,
        candidates: &mut Vec<RouteCandidate>,
    ) -> Result<Option<Vec<String>>, GatewayError> {
        self.authorize_local_candidates_with_metadata(id, model, candidates)
            .await
            .map(|(providers, _)| providers)
    }

    /// SDK callers must check scopes/groups against the same key revision as model/provider grants.
    /// Return metadata from this transaction, never combine two independently read permission sets.
    pub(crate) async fn authorize_local_candidates_with_metadata(
        &self,
        id: &str,
        model: Option<&str>,
        candidates: &mut Vec<RouteCandidate>,
    ) -> Result<(Option<Vec<String>>, Option<serde_json::Value>), GatewayError> {
        let mut tx = self.read_pool.begin().await.map_err(storage_error)?;
        let key = read(&mut tx, id).await?;
        ensure_active(&key)?;
        let mut policy = restrictions(key.metadata.as_ref())?;
        policy.provider_ids =
            super::super::provider_identity::expand_restrictions(&mut tx, policy.provider_ids)
                .await?;
        if let Some(models) = policy.models {
            if !model.is_some_and(|model| models.iter().any(|allowed| allowed == model)) {
                return Err(denied("Access key does not allow this model"));
            }
        }
        if let Some(providers) = policy.provider_ids.as_ref() {
            candidates.retain(|candidate| providers.contains(&candidate.provider_account_id));
            if candidates.is_empty() {
                return Err(denied(
                    "Access key has no permitted provider for this request",
                ));
            }
        }
        tx.commit().await.map_err(storage_error)?;
        Ok((policy.provider_ids, key.metadata))
    }
}

// Scope matching never changes the actual path/method sent to an auth adapter.
fn endpoint_scope(request: &AuthRequest) -> String {
    if let Some(tail) = request.path.strip_prefix("/v1/responses/") {
        let (id, cancel) = tail
            .strip_suffix("/cancel")
            .map_or((tail, false), |id| (id, true));
        let valid_id = id.strip_prefix("resp_gw_").is_some_and(|suffix| {
            suffix.len() == 32
                && suffix
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        });
        if valid_id
            && matches!(
                (request.method.as_str(), cancel),
                ("GET" | "DELETE", false) | ("POST", true)
            )
        {
            return "responses".into();
        }
    }
    request.path.trim_start_matches("/v1/").replace('/', ".")
}

const LAST_USED_THROTTLE_TTL: std::time::Duration = std::time::Duration::from_secs(60);
const MAX_LAST_USED_THROTTLE_ENTRIES: usize = 10_000;

static LAST_USED_THROTTLE: std::sync::LazyLock<
    dashmap::DashMap<(String, String), (std::time::Instant, String)>,
> = std::sync::LazyLock::new(Default::default);

fn should_write_last_used(owner: &str, key: &GatewayAccessKeyView) -> bool {
    if key.last_used_at.is_none() {
        return true;
    }
    let cache_key = (owner.to_owned(), key.id.clone());
    let Some(entry) = LAST_USED_THROTTLE.get(&cache_key) else {
        return true;
    };
    let (written_at, ref seen_updated_at) = *entry.value();
    seen_updated_at != &key.updated_at || written_at.elapsed() >= LAST_USED_THROTTLE_TTL
}

fn note_last_used_written(owner: &str, key_id: &str, updated_at: &str) {
    let now = std::time::Instant::now();
    if LAST_USED_THROTTLE.len() >= MAX_LAST_USED_THROTTLE_ENTRIES {
        LAST_USED_THROTTLE.retain(|_, (written_at, _)| {
            now.saturating_duration_since(*written_at) < LAST_USED_THROTTLE_TTL
        });
        if LAST_USED_THROTTLE.len() >= MAX_LAST_USED_THROTTLE_ENTRIES {
            let victims: Vec<(String, String)> = LAST_USED_THROTTLE
                .iter()
                .take(64)
                .map(|entry| entry.key().clone())
                .collect();
            for victim in victims {
                LAST_USED_THROTTLE.remove(&victim);
            }
        }
    }
    LAST_USED_THROTTLE.insert(
        (owner.to_owned(), key_id.to_owned()),
        (now, updated_at.to_owned()),
    );
}

pub fn local_key_id<'a>(
    state: &crate::state::AppState,
    session: Option<&'a AuthenticatedSession>,
) -> Option<&'a str> {
    state.local_runtime.as_ref()?;
    session?
        .access_key_id
        .as_deref()
        .filter(|id| id.starts_with(ID_PREFIX))
}
