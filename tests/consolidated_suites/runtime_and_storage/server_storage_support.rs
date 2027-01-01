//! Shared isolated PostgreSQL + Redis + loopback SSE upstream harness for server storage tests.
#![allow(dead_code)]

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use http_body_util::BodyExt;
use neuro_gateway::config::{Config, GatewayRuntimeRole, GatewayStorageMode};
use neuro_gateway::db::{
    create_pg_pool, replace_access_bundle_items, save_access_bundle, save_access_key,
    UpsertAccessBundleInput, UpsertAccessKeyInput,
};
use neuro_gateway::http::router::build_router;
use neuro_gateway::state::AppState;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

pub const TEST_API_KEY_SECRET: &str = "server-storage-test-hmac-secret";
pub const TEST_MGMT_TOKEN: &str = "server-storage-test-mgmt-token";

#[derive(Debug, Clone)]
pub struct RecordedUpstreamCall {
    pub path: String,
    pub authorization: String,
    pub model: String,
}

#[derive(Debug, Clone)]
pub enum MockBehavior {
    OkSse,
    Status(StatusCode, Value),
}

#[derive(Default, Clone)]
pub struct MockUpstreamState {
    pub calls: Arc<Mutex<Vec<RecordedUpstreamCall>>>,
    pub token_behaviors: Arc<Mutex<HashMap<String, MockBehavior>>>,
}

impl MockUpstreamState {
    pub fn set_behavior(&self, bearer_token: &str, behavior: MockBehavior) {
        self.token_behaviors
            .lock()
            .unwrap()
            .insert(format!("Bearer {bearer_token}"), behavior);
    }

    pub fn recorded_calls(&self) -> Vec<RecordedUpstreamCall> {
        self.calls.lock().unwrap().clone()
    }
}

pub async fn spawn_mock_upstream() -> (String, MockUpstreamState, tokio::task::JoinHandle<()>) {
    let state = MockUpstreamState::default();
    let app = Router::new()
        .route("/v1/responses", post(mock_responses))
        .route("/v1/yc/responses", post(mock_responses))
        .route("/responses", post(mock_responses))
        .route("/v1/chat/completions", post(mock_chat))
        .route("/chat/completions", post(mock_chat))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}/v1"), state, handle)
}

async fn mock_responses(
    State(state): State<MockUpstreamState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let model = body["model"].as_str().unwrap_or_default().to_string();
    state.calls.lock().unwrap().push(RecordedUpstreamCall {
        path: "/responses".into(),
        authorization: auth.clone(),
        model: model.clone(),
    });
    if let Some(MockBehavior::Status(code, payload)) =
        state.token_behaviors.lock().unwrap().get(&auth).cloned()
    {
        return (code, Json(payload)).into_response();
    }
    if body["stream"].as_bool() == Some(true) {
        let sse = format!(
            "event: response.created\ndata: {{\"type\":\"response.created\",\"response\":{{\"id\":\"resp_mock_1\",\"status\":\"in_progress\",\"model\":\"{model}\"}}}}\n\n\
             event: response.output_text.delta\ndata: {{\"type\":\"response.output_text.delta\",\"delta\":\"OK\"}}\n\n\
             event: response.completed\ndata: {{\"type\":\"response.completed\",\"response\":{{\"id\":\"resp_mock_1\",\"status\":\"completed\",\"model\":\"{model}\",\"output\":[{{\"type\":\"message\",\"role\":\"assistant\",\"content\":[{{\"type\":\"output_text\",\"text\":\"OK\"}}]}}],\"usage\":{{\"input_tokens\":5,\"output_tokens\":2,\"total_tokens\":7}}}}}}\n\n"
        );
        return Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/event-stream")
            .body(Body::from(sse))
            .unwrap();
    }
    Json(json!({
        "id": "resp_mock_1",
        "object": "response",
        "status": "completed",
        "model": model,
        "output": [{
            "type": "message",
            "role": "assistant",
            "content": [{ "type": "output_text", "text": "OK" }]
        }],
        "usage": { "input_tokens": 5, "output_tokens": 2, "total_tokens": 7 }
    }))
    .into_response()
}

async fn mock_chat(
    State(state): State<MockUpstreamState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let model = body["model"].as_str().unwrap_or_default().to_string();
    state.calls.lock().unwrap().push(RecordedUpstreamCall {
        path: "/chat/completions".into(),
        authorization: auth.clone(),
        model: model.clone(),
    });
    if let Some(MockBehavior::Status(code, payload)) =
        state.token_behaviors.lock().unwrap().get(&auth).cloned()
    {
        return (code, Json(payload)).into_response();
    }
    if body["stream"].as_bool() == Some(true) {
        let sse = format!(
            "data: {{\"id\":\"chatcmpl_1\",\"object\":\"chat.completion.chunk\",\"model\":\"{model}\",\"choices\":[{{\"index\":0,\"delta\":{{\"role\":\"assistant\",\"content\":\"OK\"}},\"finish_reason\":null}}]}}\n\n\
             data: {{\"id\":\"chatcmpl_1\",\"object\":\"chat.completion.chunk\",\"model\":\"{model}\",\"choices\":[{{\"index\":0,\"delta\":{{}},\"finish_reason\":\"stop\"}}],\"usage\":{{\"prompt_tokens\":4,\"completion_tokens\":2,\"total_tokens\":6}}}}\n\n\
             data: [DONE]\n\n"
        );
        return Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/event-stream")
            .body(Body::from(sse))
            .unwrap();
    }
    Json(json!({
        "id": "chatcmpl_1",
        "object": "chat.completion",
        "model": model,
        "choices": [{"index": 0, "message": {"role": "assistant", "content": "OK"}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 4, "completion_tokens": 2, "total_tokens": 6}
    }))
    .into_response()
}

pub fn format_rfc3339(ts: time::OffsetDateTime) -> String {
    ts.format(&time::format_description::well_known::Rfc3339)
        .unwrap()
}

pub fn make_chatgpt_jwt(email: &str, account_id: &str, exp_unix: i64, nonce: &str) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
    let claims = URL_SAFE_NO_PAD.encode(
        json!({
            "email": email,
            "exp": exp_unix,
            "jti": nonce,
            "https://api.openai.com/auth": {
                "chatgpt_account_id": account_id
            }
        })
        .to_string(),
    );
    format!("{header}.{claims}.synthetic-sig-{nonce}")
}

pub async fn connect_fixtures() -> (PgPool, deadpool_redis::Pool, String, String) {
    let db_url = std::env::var("GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL")
        .expect("GATEWAY_SERVER_STORAGE_TEST_DATABASE_URL must be set for isolated PG tests");
    let redis_url = std::env::var("GATEWAY_SERVER_STORAGE_TEST_REDIS_URL")
        .expect("GATEWAY_SERVER_STORAGE_TEST_REDIS_URL must be set for isolated Redis tests");
    let pg = create_pg_pool(&db_url).await.expect("connect test pg");
    let redis = neuro_gateway::redis::pool::create_pool(&redis_url).expect("connect test redis");
    (pg, redis, db_url, redis_url)
}

pub async fn reset_database_and_redis(pg: &PgPool, redis: &deadpool_redis::Pool) {
    sqlx::raw_sql(
        r#"
        TRUNCATE TABLE
          gateway_route_config_migration_backups,
          gateway_route_config_identity_links,
          gateway_route_config_revisions,
          gateway_route_config_state,
          gateway_request_audits,
          gateway_access_key_aggregate_memberships,
          gateway_access_key_bundle_bindings,
          gateway_access_bundle_items,
          gateway_access_key_balances,
          gateway_access_keys,
          gateway_access_bundles,
          gateway_platform_access_catalog,
          gateway_provider_capability_catalog,
          gateway_model_aliases,
          gateway_provider_credential_model_states,
          gateway_provider_credentials,
          gateway_provider_accounts
        CASCADE;
        "#,
    )
    .execute(pg)
    .await
    .expect("truncate test tables");
    let mut conn = redis.get().await.expect("redis conn");
    let _: () = redis::cmd("FLUSHDB")
        .query_async(&mut conn)
        .await
        .expect("flush test redis");
}

pub async fn build_server_state(
    db_url: &str,
    redis_url: &str,
    routes_file: PathBuf,
    state_dir: PathBuf,
    namespace: &str,
) -> Arc<AppState> {
    let mut config =
        Config::default_for_tests(db_url, redis_url, routes_file, state_dir, namespace);
    config.storage_mode = GatewayStorageMode::Server;
    config.runtime_role = GatewayRuntimeRole::Standalone;
    Box::pin(neuro_gateway::runtime::build_app_state(config))
        .await
        .expect("build server AppState")
}

trait ConfigExt {
    fn default_for_tests(
        db_url: &str,
        redis_url: &str,
        routes_file: PathBuf,
        state_dir: PathBuf,
        namespace: &str,
    ) -> Config;
}

impl ConfigExt for Config {
    fn default_for_tests(
        db_url: &str,
        redis_url: &str,
        routes_file: PathBuf,
        state_dir: PathBuf,
        namespace: &str,
    ) -> Config {
        let mut console = neuro_gateway::console::ConsoleConfig::default();
        console.routes_file = routes_file;
        console.state_dir = state_dir;
        console.redis_namespace = namespace.to_string();
        Config {
            console,
            runtime_role: GatewayRuntimeRole::Standalone,
            storage_mode: GatewayStorageMode::Server,
            port: 0,
            redis_url: redis_url.to_string(),
            database_url: Some(db_url.to_string()),
            upstream_timeout_secs: 10,
            max_request_body_bytes: 1024 * 1024,
            max_body_chat_completions_bytes: 1024 * 1024,
            max_body_completions_bytes: 1024 * 1024,
            max_body_messages_bytes: 1024 * 1024,
            max_body_responses_bytes: 1024 * 1024,
            max_body_embeddings_bytes: 1024 * 1024,
            max_body_audio_transcriptions_bytes: 8 * 1024 * 1024,
            max_body_audio_speech_bytes: 1024 * 1024,
            max_body_search_bytes: 512 * 1024,
            max_body_fetch_bytes: 512 * 1024,
            max_body_research_bytes: 512 * 1024,
            max_body_images_generations_bytes: 1024 * 1024,
            max_body_images_edits_bytes: 1024 * 1024,
            max_body_music_bytes: 1024 * 1024,
            max_body_videos_bytes: 1024 * 1024,
            response_cache_ttl_secs: 300,
            response_cache_max_size_bytes: 512 * 1024,
            quota_pre_deduct_estimate_ratio: 1.2,
            usage_report_batch_size: 100,
            provider_probe_interval_secs: 30,
            log_level: "warn".to_string(),
            gateway_api_key: None,
            gateway_api_key_secret: Some(TEST_API_KEY_SECRET.to_string()),
            gateway_management_token: Some(TEST_MGMT_TOKEN.to_string()),
            gateway_keepalive_bearer_token: None,
            default_project_id: "platform-default-project".to_string(),
            gateway_inbound_api_key_header_aliases: Vec::new(),
            provider_credential_folder_sync_enabled: false,
            provider_credential_folder_sync_root_dir: None,
            provider_credential_folder_sync_interval_secs: 30,
            provider_credential_folder_sync_import_enabled: false,
            provider_credential_folder_sync_export_enabled: false,
            provider_credential_folder_sync_watch_enabled: false,
            provider_credential_folder_sync_watch_debounce_millis: 1500,
            provider_credential_folder_sync_delete_missing: false,
            provider_credential_refresh_enabled: false,
            provider_credential_refresh_interval_secs: 3600,
            provider_credential_refresh_before_secs: 86_400,
            provider_credential_refresh_batch_limit: 100,
            provider_credential_refresh_lock_ttl_secs: 300,
            credential_stock_monitor_enabled: false,
            credential_stock_monitor_interval_secs: 60,
            credential_pool_automation: Default::default(),
            splitter_worker_executable_path: None,
            splitter_initial_worker_port: 1,
            splitter_ready_timeout_secs: 1,
            splitter_ready_poll_interval_millis: 10,
            splitter_reload_shutdown_timeout_secs: 1,
        }
    }
}

pub async fn provision_bundle_and_key(
    pg: &PgPool,
    redis: &deadpool_redis::Pool,
    slug: &str,
    key_name: &str,
    platform_access_ids: &[String],
) -> (String, String, String) {
    let bundle = save_access_bundle(
        pg,
        redis,
        None,
        UpsertAccessBundleInput {
            project_id: Some("platform-default-project".into()),
            slug: slug.into(),
            display_name: slug.into(),
            billing_mode: "time_pass".into(),
            status: "active".into(),
            description: None,
            metadata: None,
        },
    )
    .await
    .expect("create bundle");
    if !platform_access_ids.is_empty() {
        replace_access_bundle_items(pg, redis, &bundle.id, platform_access_ids)
            .await
            .expect("bind bundle items");
    }
    let key = save_access_key(
        pg,
        redis,
        None,
        Some(TEST_API_KEY_SECRET),
        UpsertAccessKeyInput {
            owner_type: "user".into(),
            owner_id: format!("owner-{slug}"),
            resolved_project_id: "platform-default-project".into(),
            resolved_tenant_id: "platform-default-tenant".into(),
            key_kind: "normal".into(),
            public_key_prefix: "neuro".into(),
            display_name: key_name.into(),
            expires_at: None,
            metadata: None,
            bundle_ids: vec![bundle.id.clone()],
        },
    )
    .await
    .expect("create key");
    sqlx::query(
        r#"
        INSERT INTO gateway_access_key_balances (
          access_key_id, balance_mode, status, unlimited_until, updated_at
        ) VALUES ($1, 'time_pass', 'active', now() + interval '365 days', now())
        ON CONFLICT (access_key_id) DO UPDATE SET
          balance_mode = 'time_pass', status = 'active',
          unlimited_until = now() + interval '365 days', updated_at = now()
        "#,
    )
    .bind(&key.id)
    .execute(pg)
    .await
    .expect("grant unlimited balance");
    (bundle.id, key.id, key.token.expect("signed token"))
}

pub async fn send_post_json(
    state: &Arc<AppState>,
    path: &str,
    bearer: &str,
    body: Value,
) -> (StatusCode, String) {
    let response = build_router(Arc::clone(state))
        .oneshot(
            Request::post(path)
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

pub async fn send_get(state: &Arc<AppState>, path: &str, bearer: &str) -> (StatusCode, Value) {
    let response = build_router(Arc::clone(state))
        .oneshot(
            Request::get(path)
                .header("authorization", format!("Bearer {bearer}"))
                .header("x-management-token", bearer)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes))),
    )
}
