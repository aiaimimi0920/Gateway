#![recursion_limit = "256"]
//! Isolated loopback benchmark of the real Gateway streaming pipeline.
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bytes::Bytes;
use futures::StreamExt;
use neuro_gateway::concurrency::aimd::AimdConfig;
use neuro_gateway::concurrency::registry::ConcurrencyRegistry;
use neuro_gateway::config::{Config, GatewayRuntimeRole};
use neuro_gateway::console::{ConsoleAuthRuntime, ConsoleConfig, ConsoleConfigValues};
use neuro_gateway::credential_store::CredentialMemoryCache;
use neuro_gateway::http::sse::into_sse_response;
use neuro_gateway::pipeline::{stage_send, PipelineContext, PipelineOutput};
use neuro_gateway::protocol::canonical::EndpointKind;
use neuro_gateway::protocol::openai::normalize_chat_completions;
use neuro_gateway::routing::candidate::{ProviderExecutionMode, RouteCandidate};
use neuro_gateway::routing::config::RouteConfigStore;
use neuro_gateway::state::{
    AppState, GatewayLifecycleState, GatewayShutdownHandle, ProviderCredentialFolderSyncRuntime,
};
use neuro_gateway::upstream::client::UpstreamClient;
use serde_json::{json, Value};
use tokio::sync::{oneshot, watch, Mutex};

const NORMAL_DELTAS: usize = 128;
const NORMAL_FRAMES: usize = NORMAL_DELTAS + 2;
const LARGE_PAYLOAD_BYTES: usize = 128 * 1024;
const LARGE_FRAMES: usize = 34;

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("upstream") => run_upstream().await,
        Some("server") => {
            let port: u16 = args.next().expect("upstream port").parse().unwrap();
            assert_ne!(port, 4200);
            run_server(port).await;
        }
        Some("client") => {
            let port: u16 = args.next().expect("gateway port").parse().unwrap();
            let mode = args.next().expect("client mode");
            assert_ne!(port, 4200);
            run_client(port, &mode).await;
        }
        other => panic!("usage: sse_pipeline_bench <upstream|server|client> ... (got {other:?})"),
    }
}

async fn run_upstream() {
    let (tx, mut rx) = oneshot::channel::<()>();
    let (cancel_tx, cancel_rx) = watch::channel(false);
    let state = (Arc::new(Mutex::new(Some(tx))), cancel_rx);
    let app = Router::new()
        .route("/v1/chat/completions", post(upstream_chat))
        .route(
            "/__shutdown",
            post(
                |State((sd, _)): State<(
                    Arc<Mutex<Option<oneshot::Sender<()>>>>,
                    watch::Receiver<bool>,
                )>| async move {
                    if let Some(tx) = sd.lock().await.take() {
                        let _ = tx.send(());
                    }
                    StatusCode::OK
                },
            ),
        )
        .with_state(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    assert_ne!(port, 4200);
    println!("PORT {port}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = (&mut rx).await;
            let _ = cancel_tx.send(true);
        })
        .await
        .unwrap();
}

async fn upstream_chat(
    State((_, mut cancel_rx)): State<(
        Arc<Mutex<Option<oneshot::Sender<()>>>>,
        watch::Receiver<bool>,
    )>,
    Json(body): Json<Value>,
) -> Response {
    let raw = body.to_string();
    let stream: futures::stream::BoxStream<'static, Result<Bytes, std::io::Error>> = if raw
        .contains("__BENCH_CANCEL__")
    {
        let head = futures::stream::iter((0..4).map(|idx| {
                Ok::<_, std::io::Error>(Bytes::from(format!(
                    "data: {{\"id\":\"s\",\"model\":\"upstream-model\",\"choices\":[{{\"index\":0,\"delta\":{{\"content\":\"c{idx}\"}},\"finish_reason\":null}}]}}\n\n"
                )))
            }));
        let tail = futures::stream::once(async move {
            let _ = cancel_rx.wait_for(|v| *v).await;
            Ok::<_, std::io::Error>(Bytes::new())
        });
        Box::pin(head.chain(tail))
    } else if raw.contains("__BENCH_LARGE__") {
        let big = "x".repeat(LARGE_PAYLOAD_BYTES);
        let mut frames = Vec::with_capacity(LARGE_FRAMES);
        frames.push(Ok(Bytes::from(format!(
                "data: {{\"id\":\"big\",\"model\":\"upstream-model\",\"choices\":[{{\"index\":0,\"delta\":{{\"content\":\"{big}\"}},\"finish_reason\":null}}]}}\n\n"
            ))));
        for idx in 0..31 {
            frames.push(Ok(Bytes::from(format!(
                    "data: {{\"id\":\"big\",\"model\":\"upstream-model\",\"choices\":[{{\"index\":0,\"delta\":{{\"content\":\"t{idx}\"}},\"finish_reason\":null}}]}}\n\n"
                ))));
        }
        frames.push(Ok(Bytes::from_static(
                b"data: {\"id\":\"big\",\"model\":\"upstream-model\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":64,\"completion_tokens\":32,\"total_tokens\":96}}\n\n",
            )));
        frames.push(Ok(Bytes::from_static(b"data: [DONE]\n\n")));
        Box::pin(futures::stream::iter(frames))
    } else {
        let mut frames = Vec::with_capacity(NORMAL_FRAMES);
        for idx in 0..NORMAL_DELTAS {
            frames.push(Ok(Bytes::from(format!(
                    "data: {{\"id\":\"norm\",\"object\":\"chat.completion.chunk\",\"model\":\"upstream-model\",\"choices\":[{{\"index\":0,\"delta\":{{\"content\":\"token-{idx:04} \"}},\"finish_reason\":null}}]}}\n\n"
                ))));
        }
        frames.push(Ok(Bytes::from_static(
                b"data: {\"id\":\"norm\",\"object\":\"chat.completion.chunk\",\"model\":\"upstream-model\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":128,\"completion_tokens\":128,\"total_tokens\":256}}\n\n",
            )));
        frames.push(Ok(Bytes::from_static(b"data: [DONE]\n\n")));
        Box::pin(futures::stream::iter(frames))
    };
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/event-stream")],
        axum::body::Body::from_stream(stream),
    )
        .into_response()
}

struct TempDir(PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone)]
struct ServerCtx {
    state: Arc<AppState>,
    candidate: RouteCandidate,
    shutdown: Arc<Mutex<Option<oneshot::Sender<()>>>>,
}

async fn run_server(upstream_port: u16) {
    let dir = std::env::temp_dir().join(format!("gateway-perf-bench-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let _temp = TempDir(dir.clone());
    let console = ConsoleConfig::from_values(ConsoleConfigValues {
        state_dir: Some(dir.clone()),
        routes_file: Some(dir.join("routes.yaml")),
        ..Default::default()
    })
    .unwrap();
    let config = bench_config(console);
    let redis_pool = deadpool_redis::Config::from_url(config.redis_url.clone())
        .create_pool(Some(deadpool_redis::Runtime::Tokio1))
        .unwrap();
    let console_auth = Arc::new(ConsoleAuthRuntime::new(&config.console, None).unwrap());
    let state = Arc::new(AppState {
        config,
        redis_pool,
        pg_pool: None,
        local_runtime: None,
        upstream_client: UpstreamClient::new(30),
        concurrency_registry: ConcurrencyRegistry::new(AimdConfig::default()),
        routing_latency: Default::default(),
        auth_adapters: Vec::new(),
        filter_config: None,
        route_config: Arc::new(RouteConfigStore::new()),
        route_config_runtime: None,
        console_auth,
        credential_cache: CredentialMemoryCache::new(30),
        lifecycle: GatewayLifecycleState::default(),
        shutdown: GatewayShutdownHandle::default(),
        provider_credential_folder_sync: ProviderCredentialFolderSyncRuntime::new(false),
        credential_pool_automation: Arc::new(
            neuro_gateway::credential_pool_automation::CredentialPoolAutomationRuntime::disabled(),
        ),
    });
    let candidate = RouteCandidate {
        provider_account_id: "cred:bench-synthetic".to_string(),
        provider_credential_id: None,
        max_concurrent_requests: None,
        label: "bench-upstream".to_string(),
        payload: serde_json::from_value(json!({
            "adapter": "openai_compatible",
            "base_url": format!("http://127.0.0.1:{upstream_port}"),
            "api_key": "bench-synthetic-token",
            "execution_mode": "direct_http"
        }))
        .unwrap(),
        protocol_family: "openai".to_string(),
        protocol_profile: "openai".to_string(),
        supported_protocol_families: vec!["openai_chat".to_string()],
        adapter: "openai_compatible".to_string(),
        model_alias: None,
        upstream_model: Some("upstream-model".to_string()),
        resolved_execution_mode: ProviderExecutionMode::DirectHttp,
        priority: 100,
        weight: 1,
        failure_count: 0,
        cooldown_until: None,
        routing_score: None,
        routing_health_weight: None,
        routing_capacity_weight: None,
        routing_degraded: None,
        routing_breaker_open: None,
        routing_degradation_reasons: Vec::new(),
        model_fallback_hop: 0,
    };
    let (tx, rx) = oneshot::channel::<()>();
    let ctx = ServerCtx {
        state: Arc::clone(&state),
        candidate,
        shutdown: Arc::new(Mutex::new(Some(tx))),
    };
    let app = Router::new()
        .route("/v1/chat/completions", post(gw_chat))
        .route("/__stats", get(gw_stats))
        .route("/__shutdown", post(gw_shutdown))
        .with_state(ctx);
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    assert_ne!(port, 4200);
    println!("PORT {port}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = rx.await;
        })
        .await
        .unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        while Arc::strong_count(&state) > 1 {
            tokio::task::yield_now().await;
        }
    })
    .await;
}

async fn gw_chat(State(sc): State<ServerCtx>, Json(body): Json<Value>) -> Response {
    let canonical = normalize_chat_completions(body).unwrap();
    let mut ctx = PipelineContext::new(canonical, None);
    ctx.candidates = vec![sc.candidate];
    match stage_send::run(&mut ctx, &sc.state).await {
        Ok(PipelineOutput::Sse(stream)) => {
            into_sse_response(stream, EndpointKind::ChatCompletions).into_response()
        }
        Ok(_) => (StatusCode::INTERNAL_SERVER_ERROR, "unexpected non-sse").into_response(),
        Err(err) => err.into_response(),
    }
}

async fn gw_stats(State(sc): State<ServerCtx>) -> Json<Value> {
    let all = sc.state.concurrency_registry.snapshot_all();
    let active: usize = all.values().map(|s| s.active_count).sum();
    let successes: usize = all.values().map(|s| s.consecutive_successes).sum();
    Json(json!({"active_count": active, "consecutive_successes": successes}))
}

async fn gw_shutdown(State(sc): State<ServerCtx>) -> StatusCode {
    if let Some(tx) = sc.shutdown.lock().await.take() {
        let _ = tx.send(());
    }
    StatusCode::OK
}

async fn run_client(port: u16, mode: &str) {
    let warm = reqwest::Client::builder().no_proxy().build().unwrap();
    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
    match mode {
        "serial" => {
            for i in 0..48usize {
                let is_cold = i % 8 == 0;
                let client = if is_cold {
                    reqwest::Client::builder()
                        .no_proxy()
                        .pool_max_idle_per_host(0)
                        .build()
                        .unwrap()
                } else {
                    warm.clone()
                };
                let (first_ns, total_ns, bytes) =
                    send_sse(&client, &url, "normal", NORMAL_FRAMES).await;
                println!(
                    "REQ {i} {} {first_ns} {total_ns} {bytes}",
                    u8::from(is_cold)
                );
            }
        }
        "concurrent" => {
            run_wave(&warm, &url, 0, "normal", NORMAL_FRAMES).await;
            run_wave(&warm, &url, 1, "large", LARGE_FRAMES).await;
            for w in 2..=6 {
                run_wave(&warm, &url, w, "normal", NORMAL_FRAMES).await;
            }
            let mut cancel_tasks = Vec::new();
            for _ in 0..4 {
                let c = reqwest::Client::builder()
                    .no_proxy()
                    .pool_max_idle_per_host(0)
                    .build()
                    .unwrap();
                let u = url.clone();
                cancel_tasks.push(tokio::spawn(async move {
                    let resp = c
                        .post(&u)
                        .json(&json!({"model":"m","stream":true,"messages":[{"role":"user","content":"__BENCH_CANCEL__"}]}))
                        .send()
                        .await
                        .unwrap();
                    assert_eq!(resp.status(), 200);
                    let mut stream = resp.bytes_stream();
                    let _ = stream.next().await.unwrap().unwrap();
                    drop(stream);
                }));
            }
            for t in cancel_tasks {
                t.await.unwrap();
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
            run_wave(&warm, &url, 7, "normal", NORMAL_FRAMES).await;
            let stats: Value = warm
                .get(format!("http://127.0.0.1:{port}/__stats"))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            println!(
                "CANCEL_STATS {} {}",
                stats["active_count"].as_u64().unwrap(),
                stats["consecutive_successes"].as_u64().unwrap()
            );
        }
        other => panic!("unknown client mode: {other}"),
    }
}

async fn run_wave(
    client: &reqwest::Client,
    url: &str,
    wave: usize,
    tag: &str,
    expected_frames: usize,
) {
    let start = Instant::now();
    let mut tasks = Vec::with_capacity(8);
    for _ in 0..8 {
        let c = client.clone();
        let u = url.to_string();
        let t = tag.to_string();
        tasks.push(tokio::spawn(async move {
            send_sse(&c, &u, &t, expected_frames).await
        }));
    }
    let mut ok = 0usize;
    for t in tasks {
        let (first_ns, total_ns, bytes) = t.await.unwrap();
        println!("CREQ {wave} {first_ns} {total_ns} {bytes}");
        ok += 1;
    }
    println!("WAVE {wave} {} {ok}", start.elapsed().as_nanos());
}

async fn send_sse(
    client: &reqwest::Client,
    url: &str,
    tag: &str,
    expected_frames: usize,
) -> (u128, u128, usize) {
    let content = match tag {
        "large" => "__BENCH_LARGE__",
        _ => "hello",
    };
    let start = Instant::now();
    let resp = client
        .post(url)
        .json(&json!({
            "model": "gpt-4o",
            "stream": true,
            "messages": [{"role": "user", "content": content}]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let mut stream = resp.bytes_stream();
    let mut buf = Vec::<u8>::new();
    let mut frames = 0usize;
    let mut total_bytes = 0usize;
    let mut first_ns = None;
    while let Some(item) = stream.next().await {
        let chunk = item.unwrap();
        total_bytes += chunk.len();
        buf.extend_from_slice(&chunk);
        while let Some(pos) = buf.windows(2).position(|w| w == b"\n\n") {
            let line = &buf[..pos];
            if !line.starts_with(b":") && !line.is_empty() {
                if first_ns.is_none() {
                    first_ns = Some(start.elapsed().as_nanos());
                }
                frames += 1;
            }
            buf.drain(..pos + 2);
        }
    }
    assert_eq!(frames, expected_frames, "unexpected frame count");
    (first_ns.unwrap(), start.elapsed().as_nanos(), total_bytes)
}

fn bench_config(console: ConsoleConfig) -> Config {
    Config {
        console,
        runtime_role: GatewayRuntimeRole::Standalone,
        storage_mode: Default::default(),
        port: 0,
        redis_url: "redis://127.0.0.1:1".to_string(),
        database_url: None,
        upstream_timeout_secs: 30,
        max_request_body_bytes: 1024 * 1024,
        max_body_chat_completions_bytes: 1024 * 1024,
        max_body_completions_bytes: 1024 * 1024,
        max_body_messages_bytes: 1024 * 1024,
        max_body_responses_bytes: 1024 * 1024,
        max_body_embeddings_bytes: 1024 * 1024,
        max_body_audio_transcriptions_bytes: 1024 * 1024,
        max_body_audio_speech_bytes: 1024 * 1024,
        max_body_search_bytes: 1024 * 1024,
        max_body_fetch_bytes: 1024 * 1024,
        max_body_research_bytes: 1024 * 1024,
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
        gateway_api_key_secret: None,
        gateway_management_token: None,
        gateway_keepalive_bearer_token: None,
        default_project_id: "perf-bench".to_string(),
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
        splitter_initial_worker_port: 4201,
        splitter_ready_timeout_secs: 120,
        splitter_ready_poll_interval_millis: 500,
        splitter_reload_shutdown_timeout_secs: 600,
    }
}
