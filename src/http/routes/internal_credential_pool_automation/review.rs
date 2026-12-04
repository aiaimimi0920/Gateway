//! Management-only reviewed cleanup. No secret material is returned in either DTO.
use super::*;
use crate::credential_pool_automation::maintenance::{self, PruneSelection};
use axum::response::{IntoResponse, Response};
use axum::{body::to_bytes, extract::Request, http::StatusCode};

// Preserve the existing route-local limit, applied after authorization.
const MAX_PRUNE_SELECTION_BYTES: usize = 64 * 1024;

pub async fn preview_credential_prune(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Path(provider_id): Path<String>,
) -> Result<Response, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let preview = maintenance::preview(&state, &provider_id).await?;
    Ok(no_store(serde_json::json!({ "preview": preview })))
}

pub async fn apply_credential_prune(
    State(state): State<Arc<AppState>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Path(provider_id): Path<String>,
    request: Request,
) -> Result<Response, GatewayError> {
    assert_management_access(state.as_ref(), token.as_deref(), &headers)?;
    let body = to_bytes(request.into_body(), MAX_PRUNE_SELECTION_BYTES)
        .await
        .map_err(|error| {
            let mut failure =
                GatewayError::bad_request("Could not read reviewed credential prune selection")
                    .with_code("credential_prune_selection_invalid");
            if std::error::Error::source(&error)
                .is_some_and(|source| source.is::<http_body_util::LengthLimitError>())
            {
                failure.http_status = Some(StatusCode::PAYLOAD_TOO_LARGE.as_u16());
            }
            failure
        })?;
    let selection: PruneSelection = serde_json::from_slice(&body).map_err(|_| {
        GatewayError::bad_request("Invalid reviewed credential prune selection")
            .with_code("credential_prune_selection_invalid")
    })?;
    let receipt = maintenance::apply(&state, &provider_id, selection).await?;
    Ok(no_store(serde_json::json!({ "receipt": receipt })))
}

fn no_store(value: Value) -> Response {
    (
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(value),
    )
        .into_response()
}
