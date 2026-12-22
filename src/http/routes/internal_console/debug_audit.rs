//! No anonymous/internal service exception, no passwordless marker or forwarded peer.
use super::{chatgpt_oauth::authorize_actor, json_with_no_store};
use crate::{
    debug_audit::{Hub, Settings},
    error::GatewayError,
    http::extractors::OptionalBearerToken,
    state::AppState,
};
use axum::{
    extract::{ConnectInfo, State},
    http::HeaderMap,
    response::Response,
    Extension, Json,
};
use std::{net::SocketAddr, sync::Arc};

#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Operation {
    Status,
    Configure {
        settings: Settings,
    },
    Clear {
        confirm: String,
        generation: u64,
    },
    Detail {
        id: String,
        baseline: Option<String>,
        raw: bool,
    },
}
pub(crate) async fn operate(
    State(state): State<Arc<AppState>>,
    Extension(hub): Extension<Arc<Hub>>,
    peer: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(bearer): OptionalBearerToken,
    headers: HeaderMap,
    Json(op): Json<Operation>,
) -> Result<Response, GatewayError> {
    let peer = peer.ok_or_else(|| GatewayError::unauthorized("Trusted peer required"))?;
    if !peer.0.ip().to_canonical().is_loopback()
        || headers.keys().any(|name| {
            matches!(
                name.as_str(),
                "forwarded" | "x-real-ip" | "cf-connecting-ip"
            ) || name.as_str().starts_with("x-forwarded-")
        })
    {
        return Err(GatewayError::unauthorized(
            "Local management connection required",
        ));
    }
    authorize_actor(
        &state,
        &headers,
        bearer.as_deref(),
        Some(&peer),
        !matches!(op, Operation::Status),
        true,
    )?;
    let result = match op {
        Operation::Status => hub.status().await?,
        Operation::Configure { settings } => hub.configure(settings).await?,
        Operation::Clear {
            confirm,
            generation,
        } => {
            if confirm != "CLEAR_DEBUG_CONTEXTS" {
                return Err(GatewayError::bad_request("Confirm Debug scope"));
            }
            hub.clear(generation).await?
        }
        Operation::Detail { id, baseline, raw } => {
            if std::iter::once(&id)
                .chain(baseline.iter())
                .any(|id| id.is_empty() || id.len() > 256 || id.contains(char::is_control))
            {
                return Err(GatewayError::bad_request("Invalid audit ID"));
            }
            hub.detail(id, baseline, raw).await?
        }
    };
    tokio::task::spawn_blocking(move || json_with_no_store(result))
        .await
        .map_err(|_| crate::debug_audit::unavailable())
}
