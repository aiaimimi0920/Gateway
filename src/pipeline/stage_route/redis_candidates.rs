//! Redis credential resolution (explicit X-Credential-Ref and two-tier model index).

use std::borrow::Cow;

use tracing::{debug, warn};

use crate::error::GatewayError;
use crate::pipeline::PipelineContext;
use crate::redis::credential_cache::{get_credential, lookup_credentials_by_model, CredentialKind};
use crate::routing::candidate::RouteCandidate;
use crate::routing::credential_routing::credential_to_candidate;
use crate::state::AppState;

pub(super) async fn resolve_redis_candidates(
    ctx: &PipelineContext,
    state: &AppState,
    credential_ref: Option<&str>,
    model: Option<&str>,
    project_id: &str,
    user_id: Option<&str>,
) -> Result<Vec<RouteCandidate>, GatewayError> {
    let mut redis_candidates = Vec::new();

    if let Some(cred_ref) = credential_ref {
        // User-specific credential via X-Credential-Ref.
        // SECURITY: verify the credential belongs to this user or is a
        // platform credential in the same project.
        match get_credential(&state.redis_pool, cred_ref).await {
            Ok(Some(cred)) => {
                let allowed = match cred.kind {
                    CredentialKind::UserOwned | CredentialKind::AccountCredential => {
                        user_id.is_some_and(|uid| cred.user_id == uid)
                    }
                    CredentialKind::PlatformUnlimited | CredentialKind::PlatformLimited => {
                        cred.project_id == project_id
                    }
                };

                if !allowed {
                    warn!(
                        req_id = %ctx.req_id,
                        credential_ref = cred_ref,
                        cred_user = %cred.user_id,
                        req_user = ?user_id,
                        "X-Credential-Ref ownership mismatch; rejecting"
                    );
                    return Err(GatewayError::unauthorized(
                        "Credential does not belong to the requesting user",
                    ));
                }

                let m = model.unwrap_or("");
                if !m.is_empty() && !cred.supports_model(m) {
                    return Err(GatewayError::bad_request(format!(
                        "Requested credential '{}' does not support model '{}'",
                        cred_ref, m
                    )));
                }

                match credential_to_candidate(&cred, m) {
                    Some(candidate) => redis_candidates.push(candidate),
                    None => {
                        return Err(GatewayError::bad_request(format!(
                            "Requested credential '{}' is missing required runtime fields",
                            cred_ref
                        )));
                    }
                }
            }
            Ok(None) => {
                warn!(
                    req_id = %ctx.req_id,
                    credential_ref = cred_ref,
                    "X-Credential-Ref credential not found"
                );
                return Err(GatewayError::bad_request(format!(
                    "Requested credential '{}' was not found",
                    cred_ref
                )));
            }
            Err(e) => {
                warn!(
                    req_id = %ctx.req_id,
                    credential_ref = cred_ref,
                    error = %e,
                    "X-Credential-Ref lookup failed"
                );
                return Err(
                    GatewayError::server_error("Failed to resolve requested credential")
                        .with_code("credential_lookup_failed"),
                );
            }
        }
    }

    // If no explicit credential resolved, query the credential pool.
    // Two-tier cache: in-memory first (O(1)), then Redis model index.
    if redis_candidates.is_empty() && state.local_runtime.is_none() {
        if let Some(m) = model {
            let cache_scope = match user_id {
                Some(uid) if !uid.is_empty() => Cow::Owned(format!("{project_id}:u:{uid}")),
                _ => Cow::Borrowed(project_id),
            };
            if let Some(cached) = state.credential_cache.get(&cache_scope, m) {
                debug!(
                    req_id = %ctx.req_id,
                    model = m,
                    count = cached.len(),
                    "credential cache HIT (in-memory)"
                );
                for cred in &cached {
                    if let Some(candidate) = credential_to_candidate(cred, m) {
                        redis_candidates.push(candidate);
                    }
                }
            } else {
                match lookup_credentials_by_model(&state.redis_pool, m, user_id).await {
                    Ok(creds) => {
                        debug!(
                            req_id = %ctx.req_id,
                            model = m,
                            count = creds.len(),
                            "credential cache MISS -> Redis model index"
                        );
                        state.credential_cache.put(&cache_scope, m, creds.clone());
                        for cred in &creds {
                            if let Some(candidate) = credential_to_candidate(cred, m) {
                                redis_candidates.push(candidate);
                            }
                        }
                    }
                    Err(e) => {
                        debug!(
                            req_id = %ctx.req_id,
                            error = %e,
                            "Redis credential lookup failed; falling back to YAML"
                        );
                    }
                }
            }
        }
    }

    Ok(redis_candidates)
}
