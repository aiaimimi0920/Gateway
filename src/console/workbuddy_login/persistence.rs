//! Only the explicit import action may publish a credential, via the regular secret and revision gates.
use super::{unavailable, Binding};
use crate::{
    console::secrets::{redact_route_document, resolve_secret_patches, SecretPatch},
    error::GatewayError,
    protocol::workbuddy::{
        login::{uid, Account},
        Region,
    },
    provider_discovery::model_catalog::{self, CatalogProvider, ModelCatalog},
    routing::config::{RouteConfigSnapshot, RouteConfigYaml},
    state::AppState,
};
use serde_json::json;
use std::sync::Arc;

pub(super) fn target(
    state: &AppState,
    b: &Binding,
) -> Result<(Arc<RouteConfigSnapshot>, usize, Region), GatewayError> {
    if !cfg!(feature = "family-openai-compatible-official-api")
        || state.shutdown.is_requested()
        || state.lifecycle.is_draining()
        || state.config.storage_mode != crate::config::GatewayStorageMode::Local
        || state.pg_pool.is_some()
        || state
            .route_config_runtime
            .as_ref()
            .is_none_or(|r| r.coordinator().is_none())
    {
        return Err(unavailable());
    }
    let snap = state.route_config.snapshot();
    if snap.revision().id() != b.expected_revision {
        return Err(
            GatewayError::conflict("Saved configuration changed; restart login.")
                .with_code("console_revision_conflict"),
        );
    }
    let (pi, p) = snap
        .document()
        .providers
        .iter()
        .enumerate()
        .find(|(_, p)| p.id == b.provider_id)
        .ok_or_else(unavailable)?;
    let region = Region::preset(p.preset.as_deref()).ok_or_else(unavailable)?;
    if !p.explicit_credentials_only
        || p.base_url.trim_end_matches('/') != region.base()
        || b.credential_id
            .as_ref()
            .is_some_and(|id| !p.credentials.iter().any(|c| c.id.as_ref() == Some(id)))
    {
        return Err(unavailable());
    }
    Ok((snap, pi, region))
}

pub(super) struct Material {
    account: Account,
    catalog: ModelCatalog,
}
pub(super) enum CommitOutcome {
    Saved(String, String),
    Rejected(&'static str),
    Unconfirmed,
}

impl Material {
    pub fn preview(&self) -> (String, usize) {
        let account = &self.account;
        let name = account.nickname.clone().unwrap_or_else(|| {
            let end = &account.uid[account.uid.len().saturating_sub(4)..];
            format!("WorkBuddy · …{end}")
        });
        (name, self.catalog.models.len())
    }
    pub async fn load(
        state: &AppState,
        b: &Binding,
        account: Account,
    ) -> Result<Self, &'static str> {
        let (snapshot, pi, region) = target(state, b).map_err(|_| "console_revision_conflict")?;
        for c in &snapshot.document().providers[pi].credentials {
            let same = uid(region, c.api_key.as_deref().unwrap_or_default()).as_ref()
                == Some(&account.uid);
            if b.credential_id.is_some() && c.id == b.credential_id {
                if !same {
                    return Err("workbuddy_login_identity_mismatch");
                }
            } else if same {
                return Err("workbuddy_login_duplicate");
            }
        }
        let catalog =
            model_catalog::fetch_catalog(CatalogProvider::WorkBuddy(region), &account.key)
                .await
                .map_err(|_| "workbuddy_login_catalog_failed")?;
        Ok(Self { account, catalog })
    }
    fn prepare(
        self,
        state: &AppState,
        b: &Binding,
    ) -> Result<(RouteConfigYaml, String), GatewayError> {
        let (snapshot, pi, _) = target(state, b)?;
        let mut redacted = redact_route_document(snapshot.document()).map_err(|_| unavailable())?;
        let p = &mut redacted.document.providers[pi];
        let id = b
            .credential_id
            .clone()
            .unwrap_or_else(|| format!("workbuddy-{}", uuid::Uuid::new_v4()));
        let index = if b.credential_id.is_some() {
            p.credentials
                .iter()
                .position(|c| c.id.as_ref() == Some(&id))
                .ok_or_else(unavailable)?
        } else {
            let row = serde_json::from_value(json!({"id":id,"account_name":self.account.nickname}))
                .map_err(|_| unavailable())?;
            p.credentials.push(row);
            p.credentials.len() - 1
        };
        let row = &mut p.credentials[index];
        // Reauthorization must not reset model exclusions, manual models, labels or scheduling.
        if b.credential_id.is_none() {
            row.supported_models = self.catalog.models.clone();
            row.model_catalog = Some(self.catalog);
        }
        row.expires_at = None;
        row.token_expires_in_secs = None;
        let path = format!("/providers/{pi}/credentials/{index}/api_key");
        let mut patches: Vec<_> = redacted
            .secrets
            .into_iter()
            .filter(|d| d.path != path)
            .map(|d| SecretPatch::keep(d.path))
            .collect();
        patches.push(SecretPatch::replace(&path, json!(self.account.key)));
        let doc = resolve_secret_patches(snapshot.document(), redacted.document, &patches)
            .map_err(|_| unavailable())?;
        crate::console::document::validate_route_document(doc.clone())
            .map_err(|_| unavailable())?;
        Ok((doc, id))
    }
    pub async fn commit(self, state: &AppState, b: &Binding) -> CommitOutcome {
        let Ok(_publication) = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            state.lifecycle.health_control.publication.lock(),
        )
        .await
        else {
            return CommitOutcome::Rejected("workbuddy_login_rejected");
        };
        let uid = self.account.uid.clone();
        let (doc, id) = match self.prepare(state, b) {
            Ok(prepared) => prepared,
            Err(err) => {
                return CommitOutcome::Rejected(
                    if err.code.as_deref() == Some("console_revision_conflict") {
                        "console_revision_conflict"
                    } else {
                        "workbuddy_login_rejected"
                    },
                );
            }
        };
        let Some(runtime) = state.route_config_runtime.as_ref() else {
            return CommitOutcome::Rejected("workbuddy_login_rejected");
        };
        match runtime
            .commit_document(
                &b.expected_revision,
                doc,
                Some("Save WorkBuddy account".into()),
            )
            .await
        {
            Ok(revision) => CommitOutcome::Saved(id, revision.revision().id().to_owned()),
            Err(err) => match err.code() {
                "console_route_validation_failed"
                | "console_route_compilation_failed"
                | "console_persistence_locked"
                | "console_revision_collision" => {
                    CommitOutcome::Rejected("workbuddy_login_rejected")
                }
                "console_revision_conflict" => {
                    let snap = state.route_config.snapshot();
                    let present = snap
                        .document()
                        .providers
                        .iter()
                        .find(|p| p.id == b.provider_id)
                        .and_then(|p| {
                            let region = Region::preset(p.preset.as_deref())?;
                            Some(p.credentials.iter().any(|c| {
                                c.id.as_deref() == Some(id.as_str())
                                    && super::super::super::protocol::workbuddy::login::uid(
                                        region,
                                        c.api_key.as_deref().unwrap_or_default(),
                                    )
                                    .as_deref()
                                        == Some(uid.as_str())
                            }))
                        })
                        .unwrap_or(false);
                    if present {
                        CommitOutcome::Unconfirmed
                    } else {
                        CommitOutcome::Rejected("console_revision_conflict")
                    }
                }
                _ => CommitOutcome::Unconfirmed,
            },
        }
    }
}
