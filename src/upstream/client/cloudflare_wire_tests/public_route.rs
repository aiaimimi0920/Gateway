//! Public Chat ingress, real local key/group filtering, and independently observed loopback peers.
use super::{chat_path, json_answer, usage, Peer, ANALYTICS, MODEL, PORT};
use crate::{config::GatewayStorageMode, http::router::build_router, state::AppState};
use axum::{
    body::Body,
    http::{Method, Request, StatusCode, Uri},
    response::IntoResponse,
    Json, Router,
};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::net::TcpListener;
use tower::ServiceExt;

#[path = "../../../../tests/console_contract_support/mod.rs"]
mod support;

#[derive(Copy, Clone, Debug, PartialEq)]
enum Grant {
    WorkersOnly,
    Both,
    Automatic,
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Outcome {
    Below,
    Threshold,
    NoStats,
    Limited,
}

struct Backup {
    base: String,
    calls: Arc<std::sync::Mutex<Vec<(Method, Uri)>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Backup {
    async fn start() -> Self {
        let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = calls.clone();
        // Count even a malformed path or method; "zero" must not mean "failed to match a route".
        let app = Router::new().fallback(move |method: Method, uri: Uri| {
            seen.lock().unwrap().push((method, uri));
            async {
                json_answer(
                    json!({"role":"assistant","content":"backup-fixture"}),
                    "stop",
                )
            }
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { base, calls, task }
    }
}

impl Drop for Backup {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn bootstrap(grant: Grant, backup: &Backup, peer: &Peer) -> (Arc<AppState>, PathBuf) {
    let root =
        std::env::temp_dir().join(format!("gateway-local-cf-route-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root).unwrap();
    let mut config = support::test_config();
    config.storage_mode = GatewayStorageMode::Local;
    config.gateway_api_key = None;
    config.gateway_api_key_secret = None;
    config.console.management_ui_enabled = false;
    config.console.state_dir = root.join("state");
    config.console.routes_file = root.join("routes.yaml");
    config.upstream_timeout_secs = 5;
    let rules = match grant {
        // Both accounts remain eligible for the first selection, but automatic discovery
        // is not cross-provider fallback authority. Tied candidates retain declaration order.
        Grant::Automatic => json!([]),
        _ => json!([{"pattern":MODEL,"provider_ids":["workers"],"priority":100},
                    {"pattern":MODEL,"provider_ids":["backup"],"priority":1}]),
    };
    let doc = json!({"providers":[
        {"id":"workers","preset":"cloudflare-workers-ai","base_url":format!("https://api.cloudflare.com/client/v4/accounts/{}/ai/v1","a".repeat(32)),
         "request_wait":{"mode":"disabled"},"supported_models":[MODEL],"explicit_credentials_only":true,
         "credentials":[{"id":"cf-account","api_key":"selected-cf-token","supported_models":[MODEL]}]},
        {"id":"backup","adapter":"openai_compatible","base_url":backup.base,"request_wait":{"mode":"disabled"},
         "supported_models":[MODEL],"explicit_credentials_only":true,
         "credentials":[{"id":"backup-account","api_key":"synthetic-backup","supported_models":[MODEL]}]}],
        "account_groups":[{"id":"free-only","name":"Workers only","provider_credential_ids":["cf-account"]},
            {"id":"mixed","name":"Explicit backup","provider_credential_ids":["cf-account","backup-account"]}],
        "model_routes":rules});
    std::fs::write(&config.console.routes_file, doc.to_string()).unwrap();
    let mut state = Box::pin(crate::runtime::build_app_state(config))
        .await
        .unwrap();
    assert!(state.pg_pool.is_none() && state.redis_pool.is_closed());
    let client = &mut Arc::get_mut(&mut state).unwrap().upstream_client;
    client.http = peer.client.http.clone();
    client.plain_http = peer.client.plain_http.clone();
    (state, root)
}

async fn post_json(state: &Arc<AppState>, request: Request<Body>) -> (StatusCode, Value) {
    let reply = tokio::time::timeout(
        Duration::from_secs(10),
        Box::pin(build_router(state.clone()).oneshot(request)),
    )
    .await
    .expect("public route deadline")
    .unwrap();
    (reply.status(), support::parse_json(reply).await)
}

async fn run_case(grant: Grant, outcome: Outcome) {
    let analytics = match outcome {
        Outcome::Threshold => (StatusCode::OK, usage(9_000)),
        Outcome::NoStats => (StatusCode::FORBIDDEN, json!({"error":"fixture"})),
        _ => (StatusCode::OK, usage(8_999)),
    };
    let replies = match outcome {
        Outcome::Below => vec![json_answer(
            json!({"role":"assistant","content":"workers-fixture"}),
            "stop",
        )],
        Outcome::Limited => vec![(
            StatusCode::TOO_MANY_REQUESTS,
            [("retry-after", "120")],
            Json(json!({"error":{"message":"fixture rate limit"}})),
        )
            .into_response()],
        _ => vec![],
    };
    let peer = Peer::new(analytics, replies).await;
    let backup = Backup::start().await;
    let (state, root) = Box::pin(bootstrap(grant, &backup, &peer)).await;
    let metadata = match grant {
        Grant::WorkersOnly => json!({"accountGroupIds":["free-only"]}),
        Grant::Both => json!({"accountGroupIds":["mixed"]}),
        Grant::Automatic => json!({}),
    };
    let issue = Request::post("/v1/internal/gateway/access/keys")
        .header("x-management-token", support::MANAGEMENT_TOKEN)
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"ownerType":"user","ownerId":"fixture","resolvedProjectId":"local",
            "resolvedTenantId":"local","keyKind":"normal","publicKeyPrefix":"sk-gw",
            "displayName":"Workers route fixture","metadata":metadata})
            .to_string(),
        ))
        .unwrap();
    let (status, issued) = Box::pin(post_json(&state, issue)).await;
    assert_eq!(status, StatusCode::OK, "could not issue isolated key");
    let request = Request::post("/v1/chat/completions")
        .header(
            "authorization",
            format!("Bearer {}", issued["token"].as_str().unwrap()),
        )
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"model":MODEL,"messages":[{"role":"user","content":"fixture"}],
            "stream":false})
            .to_string(),
        ))
        .unwrap();
    let (status, body) = PORT
        .scope(peer.port, Box::pin(post_json(&state, request)))
        .await;
    let (analytics_calls, workers) = {
        let history = peer.calls.lock().unwrap();
        (
            history.iter().filter(|r| r.0 == ANALYTICS).count(),
            history.iter().filter(|r| r.0 == chat_path()).count(),
        )
    };
    let backup_calls = backup.calls.lock().unwrap().clone();
    let alternate = backup_calls.len();
    eprintln!("{grant:?}/{outcome:?}: HTTP {status}; analytics={analytics_calls}, workers={workers}, backup={alternate}");
    let fallback = outcome != Outcome::Below && grant == Grant::Both;
    assert_eq!(
        (analytics_calls, workers, alternate),
        (
            1,
            usize::from(matches!(outcome, Outcome::Below | Outcome::Limited)),
            usize::from(fallback)
        )
    );
    peer.history(workers);
    if let Some((method, uri)) = backup_calls.first() {
        assert_eq!(method, &Method::POST);
        assert_eq!(uri.path(), "/v1/chat/completions");
    }
    if fallback || outcome == Outcome::Below {
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["choices"][0]["message"]["content"],
            if fallback {
                "backup-fixture"
            } else {
                "workers-fixture"
            }
        );
    } else if grant == Grant::Automatic {
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
        assert_eq!(body["error"]["code"], "provider_fallback_not_authorized");
    } else {
        match outcome {
            Outcome::Threshold => {
                assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
                assert_eq!(body["error"]["code"], "cloudflare_neuron_budget_paused");
            }
            Outcome::NoStats => {
                assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
                assert_eq!(body["error"]["code"], "cloudflare_neuron_usage_unavailable");
            }
            Outcome::Limited => assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}"),
            Outcome::Below => unreachable!(),
        }
    }
    let local = state.local_runtime.as_ref().unwrap();
    let rows = local.list_audits(&Default::default()).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].route_trace.as_ref().unwrap()["routeAttemptCount"],
        workers + alternate
    );
    assert_eq!(
        rows[0].provider_account_id.as_deref(),
        if fallback {
            Some("backup")
        } else if workers == 1 {
            Some("workers")
        } else {
            None
        }
    );
    if workers + alternate == 0 {
        assert!(rows[0].upstream_status.is_none());
    }
    local.close().await;
    drop(state);
    assert_eq!(
        root.canonicalize().unwrap().parent().unwrap(),
        std::env::temp_dir().canonicalize().unwrap()
    );
    crate::local_runtime::test_support::remove_test_root(&root).await;
}

#[tokio::test]
async fn cloudflare_public_route_workers_only() {
    for outcome in [
        Outcome::Below,
        Outcome::Threshold,
        Outcome::NoStats,
        Outcome::Limited,
    ] {
        Box::pin(run_case(Grant::WorkersOnly, outcome)).await;
    }
}
#[tokio::test]
async fn cloudflare_public_route_authorized_backup() {
    for outcome in [
        Outcome::Below,
        Outcome::Threshold,
        Outcome::NoStats,
        Outcome::Limited,
    ] {
        Box::pin(run_case(Grant::Both, outcome)).await;
    }
}
#[tokio::test]
async fn cloudflare_public_route_discovery_is_not_fallback_authority() {
    for outcome in [Outcome::Threshold, Outcome::NoStats, Outcome::Limited] {
        Box::pin(run_case(Grant::Automatic, outcome)).await;
    }
}
