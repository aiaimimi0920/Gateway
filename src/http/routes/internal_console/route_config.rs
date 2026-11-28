//! Route reads, strict validation and commits share revision and protected-secret admission.

use super::{
    console_request_context, json_with_no_store, json_with_no_store_and_etag,
    not_modified_with_etag, required_console_management_token, route_config_payload,
    runtime_error_to_gateway_error, secret_patch_to_gateway_error, CommitRouteConfigRequest,
    ValidateRouteConfigRequest,
};
use crate::console::document::validate_route_document;
use crate::console::secrets::{
    freebuff_business_target_changed, redact_route_document, resolve_secret_patches,
    route_config_request_requires_secret_grant, SecretPatch,
};
use crate::console::{AuthenticatedConsoleActor, ConsoleRequestContext};
use crate::error::GatewayError;
use crate::http::extractors::OptionalBearerToken;
use crate::routing::config::RouteConfigYaml;
use crate::state::AppState;
use axum::extract::{ConnectInfo, State};
use axum::http::{
    header::{IF_MATCH, IF_NONE_MATCH},
    HeaderMap,
};
use axum::response::Response;
use axum::Json;
use std::net::SocketAddr;
use std::sync::Arc;

pub async fn get_route_config(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    let snapshot = state.route_config.snapshot();
    let revision_id = snapshot.revision().id();
    if if_none_match_matches(&headers, revision_id) {
        return Ok(not_modified_with_etag(revision_id));
    }
    Ok(json_with_no_store_and_etag(
        serde_json::json!({
            "routeConfig": route_config_payload(state.as_ref(), &snapshot)?
        }),
        revision_id,
    ))
}

pub async fn commit_route_config(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CommitRouteConfigRequest>,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    let actor = state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    assert_if_match_consistent(&headers, &body.expected_revision)?;
    let _publication = state.lifecycle.health_control.publication.lock().await;
    let runtime = state.route_config_runtime.as_ref().ok_or_else(|| {
        GatewayError::service_unavailable(
            "Gateway console runtime is not configured for route mutations",
        )
        .with_code("console_runtime_unavailable")
    })?;
    let active = state.route_config.snapshot();
    // Check the active audience under the publication lock, not an earlier UI/catalog snapshot.
    verify_route_config_secret_grant_if_required(
        state.as_ref(),
        &request,
        &actor,
        &headers,
        active.document(),
        &body.document,
        &body.secret_patches,
    )?;
    let candidate = resolve_secret_patches(active.document(), body.document, &body.secret_patches)
        .map_err(secret_patch_to_gateway_error)?;
    crate::console::cursor_import::validate_generic_update(active.document(), &candidate)?;
    crate::provider_discovery::job::validate(&candidate)
        .map_err(|error| GatewayError::bad_request(error.to_string()))?;
    if crate::provider_discovery::job::new_request(active.document(), &candidate) {
        let grant = headers
            .get("x-secret-grant")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        state
            .console_auth
            .verify_secret_grant(&request, &actor, grant)?;
    }
    let snapshot = runtime
        .commit_document(&body.expected_revision, candidate, body.message)
        .await
        .map_err(runtime_error_to_gateway_error)?;
    crate::routing::model_circuit::health_control::apply_provider_toggles(&state,active.document(),snapshot.document())
        .await.map_err(|_|GatewayError::service_unavailable("Route configuration committed, but provider health reset was not confirmed; refresh and retry the toggle")
            .with_code("provider_health_reset_failed"))?;
    crate::provider_discovery::background::schedule(&state);
    crate::site_health::runtime::schedule(&state);
    Ok(json_with_no_store(serde_json::json!({
        "routeConfig": route_config_payload(state.as_ref(), &snapshot)?,
        "committed": true
    })))
}

pub async fn validate_route_config(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<ValidateRouteConfigRequest>,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    let actor = state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    let active = state.route_config.snapshot();
    verify_route_config_secret_grant_if_required(
        state.as_ref(),
        &request,
        &actor,
        &headers,
        active.document(),
        &body.document,
        &body.secret_patches,
    )?;
    let candidate = resolve_secret_patches(active.document(), body.document, &body.secret_patches)
        .map_err(secret_patch_to_gateway_error)?;
    crate::console::cursor_import::validate_generic_update(active.document(), &candidate)?;
    let validated = validate_route_document(candidate).map_err(|diagnostics| {
        let mut error = GatewayError::bad_request(diagnostics.to_string())
            .with_code("console_route_validation_failed");
        error.http_status = Some(422);
        error
    })?;
    let redacted =
        redact_route_document(validated.document()).map_err(secret_patch_to_gateway_error)?;
    Ok(json_with_no_store(serde_json::json!({
        "validation": {
            "document": redacted.document,
            "secrets": redacted.secrets,
            "diagnostics": validated.diagnostics(),
            "requiresRepair": validated.diagnostics().requires_repair(),
        }
    })))
}

fn verify_route_config_secret_grant_if_required(
    state: &AppState,
    request: &ConsoleRequestContext,
    actor: &AuthenticatedConsoleActor,
    headers: &HeaderMap,
    active: &RouteConfigYaml,
    document: &RouteConfigYaml,
    secret_patches: &[SecretPatch],
) -> Result<(), GatewayError> {
    if !route_config_request_requires_secret_grant(document, secret_patches)
        && !freebuff_business_target_changed(active, document)
    {
        return Ok(());
    }
    let secret_grant = headers
        .get("x-secret-grant")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    state
        .console_auth
        .verify_secret_grant(request, actor, secret_grant)
}

fn assert_if_match_consistent(
    headers: &HeaderMap,
    expected_revision: &str,
) -> Result<(), GatewayError> {
    let Some(if_match) = headers.get(IF_MATCH).and_then(|value| value.to_str().ok()) else {
        return Ok(());
    };
    let if_match = if_match.trim().trim_matches('"');
    if if_match.is_empty() || if_match == expected_revision {
        return Ok(());
    }
    Err(GatewayError::bad_request(format!(
        "If-Match revision '{}' does not match expectedRevision '{}'",
        if_match, expected_revision
    ))
    .with_code("console_if_match_mismatch"))
}

fn if_none_match_matches(headers: &HeaderMap, revision_id: &str) -> bool {
    headers
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|raw| raw.split(','))
        .any(|candidate| {
            let tag = candidate.trim();
            if tag == "*" {
                return true;
            }
            let normalized = tag
                .strip_prefix("W/")
                .or_else(|| tag.strip_prefix("w/"))
                .map(str::trim)
                .unwrap_or(tag)
                .trim_matches('"');
            !normalized.is_empty() && normalized == revision_id
        })
}

#[cfg(test)]
mod tests {
    use super::{if_none_match_matches, not_modified_with_etag};
    use axum::http::{
        header::{CACHE_CONTROL, ETAG, IF_NONE_MATCH},
        HeaderMap, HeaderValue, StatusCode,
    };
    use http_body_util::BodyExt;

    #[test]
    fn matches_strong_weak_and_comma_separated_if_none_match_etags() {
        let mut exact = HeaderMap::new();
        exact.insert(IF_NONE_MATCH, HeaderValue::from_static("\"r1-deadbeef\""));
        assert!(if_none_match_matches(&exact, "r1-deadbeef"));
        assert!(!if_none_match_matches(&exact, "r2-deadbeef"));

        let mut weak_list = HeaderMap::new();
        weak_list.insert(
            IF_NONE_MATCH,
            HeaderValue::from_static("\"r0-old\", W/\"r1-deadbeef\""),
        );
        assert!(if_none_match_matches(&weak_list, "r1-deadbeef"));

        let mut empty = HeaderMap::new();
        empty.insert(IF_NONE_MATCH, HeaderValue::from_static("\"\""));
        assert!(!if_none_match_matches(&empty, ""));
    }

    #[tokio::test]
    async fn not_modified_response_sets_no_store_etag_and_empty_body() {
        let response = not_modified_with_etag("r1-deadbeef");
        assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(
            response
                .headers()
                .get(CACHE_CONTROL)
                .and_then(|v| v.to_str().ok()),
            Some("no-store")
        );
        assert_eq!(
            response.headers().get(ETAG).and_then(|v| v.to_str().ok()),
            Some("\"r1-deadbeef\"")
        );
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert!(body.is_empty());
    }
}
