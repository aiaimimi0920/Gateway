// ---------------------------------------------------------------------------
// http/router.rs — axum Router construction
// ---------------------------------------------------------------------------

use super::middleware::{body_limit_layer, request_logging};
use super::routes::{health, metrics};
use crate::state::AppState;
use axum::{extract::DefaultBodyLimit, middleware as axum_mw, routing::get, Router};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

mod analysis_reports;
mod credential_lifecycle;
mod diagnostics;
mod inference;
mod management_access;
mod management_config;
mod model_catalogs;
pub(crate) mod passwordless_auth;
mod request_audits;

/// Build the axum [`Router`] with all gateway routes mounted.
///
/// Layers are applied outside-in (bottom of the chain runs first for requests):
///   1. CORS — must be outermost so preflight OPTIONS are handled before other
///      layers reject them.
///   2. Request lifecycle + logging — reject new work during drain, track
///      in-flight requests, log every completed request, and inject
///      `X-Request-Id`.
///   3. Request body size limit — reject oversized payloads before handlers.
pub fn build_router(state: Arc<AppState>) -> Router {
    let debug = crate::debug_audit::runtime(&state);
    build_with_audit(state, debug)
}

pub(crate) fn build_with_audit(
    state: Arc<AppState>,
    debug: Arc<crate::debug_audit::Hub>,
) -> Router {
    let lan_sharing = Arc::new(super::lan_sharing::Runtime::new(&state.config.console));
    crate::site_health::runtime::schedule(&state);
    if crate::provider_discovery::job::requested(state.route_config.snapshot().document()) {
        crate::provider_discovery::background::schedule(&state);
    }
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let router =
        super::management_ui::mount(Router::new(), state.config.console.management_ui_enabled);
    let router = inference::mount(router, &state);
    let router = super::native_session::mount(router, &state);
    let router = router.layer(axum_mw::from_fn_with_state(
        debug.clone(),
        crate::debug_audit::observe,
    ));
    let router = router.layer(axum_mw::from_fn_with_state(
        state.clone(),
        crate::traffic::observe,
    ));
    let router = management_access::mount(router);
    let router = management_config::mount(router);
    let router = diagnostics::mount(router);
    let router = request_audits::mount(router);
    let router = credential_lifecycle::mount(router);
    let router = analysis_reports::mount(router);
    let router = router
        // -- Observability -----------------------------------------------
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/metrics", get(metrics::handle_metrics))
        // -- Middleware layers (applied inside-out for requests) ----------
        // Align Bytes/Json extraction with configuration instead of Axum's 2 MiB
        // default. Inner route limits (including management's 64 KiB) still win.
        .layer(DefaultBodyLimit::max(state.config.max_request_body_bytes))
        .layer(body_limit_layer(state.config.max_request_body_bytes))
        // Backups have their own bounded upload limit; shared LAN/auth/lifecycle layers still apply.
        .merge(super::routes::internal_console::backup::router())
        // Files use a dedicated bounded binary upload limit, with the same auth/LAN/lifecycle layers.
        .merge(super::routes::internal_console::mount_luma_files(
            Router::new(),
        ))
        .layer(axum::Extension(debug))
        .layer(axum::Extension(Arc::clone(&lan_sharing)))
        .layer(axum_mw::from_fn_with_state(
            lan_sharing,
            super::lan_sharing::enforce,
        ))
        .layer(axum_mw::from_fn(passwordless_auth::scope))
        .layer(axum_mw::from_fn_with_state(
            Arc::clone(&state),
            request_logging,
        ))
        .layer(cors)
        // -- State -------------------------------------------------------
        .with_state(state);
    // Private loopback transport scope only; no production route, setting or issuer override.
    #[cfg(all(test, feature = "line-accio-web-reverse-api"))]
    let router = crate::provider_credential_refresh::accio::server_peer::wrap_router(router);
    router
}
