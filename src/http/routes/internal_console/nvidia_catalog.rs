//! Explicit catalog-only reads; persistence uses the normal revision/CAS owner.
use super::{console_request_context, json_with_no_store, required_console_management_token};
use crate::{
    error::GatewayError, http::extractors::OptionalBearerToken, provider_discovery::model_catalog,
    state::AppState,
};
use axum::{
    extract::{ConnectInfo, State},
    http::HeaderMap,
    response::Response,
    Json,
};
use model_catalog::CatalogProvider;
use serde::Deserialize;
use std::{net::SocketAddr, sync::Arc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogRequest {
    credential_id: Option<String>,
    provider_id: Option<String>,
    api_key: Option<String>,
}

pub async fn read_anthropic_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::Anthropic,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_openai_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::OpenAi,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_nvidia_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::Nvidia,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_openrouter_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::OpenRouter,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_poe_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::Poe,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_groq_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::Groq,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_river_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::River,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_amd_radeon_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-amd-radeon-official-api") {
        return Err(
            GatewayError::conflict("AMD Radeon implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    read_catalog(
        CatalogProvider::AmdRadeon,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_agnes_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-agnes-official-api") {
        return Err(
            GatewayError::conflict("Agnes implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    read_catalog(
        CatalogProvider::Agnes,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_together_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-together-openai-aggregator-api") {
        return Err(
            GatewayError::conflict("Together AI implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    read_catalog(
        CatalogProvider::Together,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_workbuddy_cn_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::WorkBuddy(crate::protocol::workbuddy::Region::Cn),
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_workbuddy_global_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::WorkBuddy(crate::protocol::workbuddy::Region::Global),
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_zenmux_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-zenmux-official-api") {
        return Err(
            GatewayError::conflict("ZenMux implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    read_catalog(
        CatalogProvider::ZenMux,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_cohere_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::Cohere,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_mistral_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-mistral-openai-official-model-api") {
        return Err(
            GatewayError::conflict("Mistral implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    read_catalog(
        CatalogProvider::Mistral { vibe: false },
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_gemini_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    read_catalog(
        CatalogProvider::Gemini,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub(super) async fn read_catalog(
    kind: CatalogProvider,
    state: Arc<AppState>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    token: Option<String>,
    headers: HeaderMap,
    body: CatalogRequest,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    let management_token = required_console_management_token(token.as_deref(), &headers)?;
    let actor = state
        .console_auth
        .authenticate_management_token(&request, management_token)?;
    let grant = headers
        .get("x-secret-grant")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    state
        .console_auth
        .verify_secret_grant(&request, &actor, grant)?;
    let _slot = crate::provider_discovery::background::SLOTS
        .try_acquire()
        .map_err(|_| GatewayError::conflict("Discovery is busy; try again shortly."))?;
    let snapshot = state.route_config.snapshot();
    let invalid = || {
        GatewayError::bad_request(
            "Catalog requires an explicit matching account at its official API origin",
        )
    };
    let (key, preset) = if let Some(id) = body.credential_id {
        if body.provider_id.is_some() || body.api_key.is_some() {
            return Err(invalid());
        }
        let target = snapshot
            .select_credential_probe_target(&id)
            .ok_or_else(invalid)?;
        let provider = snapshot
            .document()
            .providers
            .iter()
            .find(|p| {
                p.id == target.provider_id
                    && p.credentials.iter().enumerate().any(|(idx, c)| {
                        crate::routing::config::effective_credential_id(&p.id, idx, c) == id
                    })
            })
            .ok_or_else(invalid)?;
        if !kind.accepts(provider.preset.as_deref(), &target.payload.base_url) {
            return Err(invalid());
        }
        (target.payload.api_key, provider.preset.as_deref())
    } else {
        let provider = snapshot
            .document()
            .providers
            .iter()
            .find(|p| Some(p.id.as_str()) == body.provider_id.as_deref())
            .ok_or_else(invalid)?;
        if !kind.accepts(provider.preset.as_deref(), &provider.base_url) {
            return Err(invalid());
        }
        (body.api_key.unwrap_or_default(), provider.preset.as_deref())
    };
    if (!matches!(kind, CatalogProvider::CommandCode) && key.is_empty())
        || key.len() > 16384
        || (!matches!(kind, CatalogProvider::WorkBuddy(_))
            && !key.bytes().all(|b| b.is_ascii_graphic()))
    {
        return Err(GatewayError::bad_request("Invalid catalog API key"));
    }
    let kind = if matches!(kind, CatalogProvider::Mistral { .. }) {
        CatalogProvider::Mistral {
            vibe: preset == Some("mistral-vibe-api"),
        }
    } else {
        kind
    };
    let catalog = match (kind, &state.upstream_client.sensenova_fixture_http) {
        (CatalogProvider::SenseNova, Some(client)) => {
            model_catalog::fetch_sensenova_fixture(client, &key).await?
        }
        _ => model_catalog::fetch_catalog(kind, &key).await?,
    };
    let actor = state
        .console_auth
        .authenticate_management_token(&request, management_token)?;
    if !actor.secret_access_granted() {
        return Err(crate::console::auth::console_secret_access_required_error());
    }
    Ok(json_with_no_store(
        serde_json::json!({"revision":snapshot.revision().id(), "catalog":catalog}),
    ))
}
pub async fn read_sensenova_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-sensenova-token-plan") {
        return Err(
            GatewayError::conflict("SenseNova implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    read_catalog(
        CatalogProvider::SenseNova,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}

pub async fn read_commandcode_model_catalog(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CatalogRequest>,
) -> Result<Response, GatewayError> {
    if !cfg!(feature = "line-commandcode-provider-api") {
        return Err(
            GatewayError::conflict("CommandCode implementation line was compiled out.")
                .with_code("gateway_provider_line_compiled_out"),
        );
    }
    read_catalog(
        CatalogProvider::CommandCode,
        state,
        connect_info,
        token,
        headers,
        body,
    )
    .await
}
