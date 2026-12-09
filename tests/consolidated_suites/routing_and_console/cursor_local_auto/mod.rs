//! Two actual ephemeral HTTP listeners; the positive control is intentionally a DIFFERENT model.
//! Never bind the real candidate to test code, even if a request supplies fixture fields.
mod codex;
mod ingress;
mod receipt;
#[path = "../../../console_contract_support/mod.rs"]
mod support;

use axum::{
    response::{IntoResponse, Response},
    Json, Router,
};
use neuro_gateway::{
    config::GatewayStorageMode, db::UpsertAccessKeyInput, http::router::build_router,
    protocol::openai, routing::config::RouteConfigStore,
};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{net::TcpListener, task::JoinHandle, time::Instant};

const AUTO: &str = "cursor-local/auto";
const FIXTURE: &str = "offline-smoke";
const CHAT: &str = "/v1/chat/completions";
const RESP: &str = "/v1/responses";

pub(super) async fn listen(router: Router) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .unwrap();
    });
    (format!("http://{address}"), task)
}

async fn mock_chat(body: Value) -> Response {
    assert_eq!(body["model"], FIXTURE);
    // Codex adds its own instructions/context. Never execute its tools or echo that context.
    let questions = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| {
            m["role"] == "user"
                && (m["content"] == receipt::QUESTION
                    || m["content"]
                        .as_array()
                        .is_some_and(|parts| parts.iter().any(|p| p["text"] == receipt::QUESTION)))
        })
        .count();
    assert_eq!(questions, 1, "expected the single fixed synthetic question");
    let wire = receipt::ndjson(&receipt::vector());
    let text = receipt::collect(wire.as_bytes(), Instant::now() + Duration::from_secs(2), 0)
        .await
        .unwrap();
    if body["stream"] != true {
        return Json(openai::build_chat_completions_success(
            "offline",
            0,
            FIXTURE,
            &text,
            None,
            &[],
            Some("stop"),
        ))
        .into_response();
    }
    let delta = openai::build_chat_completions_delta("offline", 0, FIXTURE, &text);
    let stop = openai::build_chat_completions_stop("offline", 0, FIXTURE, None);
    (
        [("content-type", "text/event-stream")],
        format!("data: {delta}\n\ndata: {stop}\n\ndata: [DONE]\n\n"),
    )
        .into_response()
}

fn doc(base: &str) -> Value {
    json!({"providers":[{"id":"canary","base_url":format!("{base}/v1"),"api_key":"synthetic",
        "chat_completions_path":"/chat/completions"}],"model_routes":[{"pattern":"*","provider_ids":["canary"]}]})
}

#[test]
fn reserve_namespace_before_discovery_aliases_and_wildcard() {
    let base = doc("http://127.0.0.1:1");
    let store =
        RouteConfigStore::from_document(serde_json::from_value(base.clone()).unwrap()).unwrap();
    for model in [AUTO, " CURSOR-LOCAL/AUTO ", "cursor-local/composer"] {
        assert!(store.resolve_candidates(Some(model)).is_empty());
    }
    assert!(!store.resolve_candidates(Some(FIXTURE)).is_empty());
    for (pointer, value) in [
        ("/aliases", json!({"shortcut":AUTO})),
        ("/providers/0/model_map", json!({"shortcut":AUTO})),
        ("/providers/0/model_map_targets", json!({"shortcut":[AUTO]})),
        ("/providers/0/supported_models", json!([AUTO])),
    ] {
        let mut bad = base.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        bad.pointer_mut(parent).unwrap()[key] = value;
        assert!(store
            .replace_document(serde_json::from_value(bad).unwrap())
            .is_err());
    }
}

pub(super) async fn isolated_state(
    root: &std::path::Path,
    routes: Value,
    timeout_secs: Option<u64>,
) -> (Arc<neuro_gateway::state::AppState>, String) {
    let mut config = support::test_config();
    if let Some(secs) = timeout_secs {
        config.upstream_timeout_secs = secs;
    }
    config.storage_mode = GatewayStorageMode::Local;
    config.gateway_api_key = None;
    config.gateway_api_key_secret = None;
    config.console.management_ui_enabled = false;
    config.console.state_dir = root.join("state");
    config.console.routes_file = root.join("routes.yaml");
    std::fs::write(
        &config.console.routes_file,
        serde_yaml::to_string(&routes).unwrap(),
    )
    .unwrap();
    let state = Box::pin(neuro_gateway::runtime::build_app_state(config))
        .await
        .unwrap();
    let metadata =
        json!({"scopes":["chat.completions","responses","messages"],"providerIds":["canary"]});
    let key = state
        .local_runtime
        .as_ref()
        .unwrap()
        .save_access_key(
            None,
            UpsertAccessKeyInput {
                owner_type: "user".into(),
                owner_id: "fixture".into(),
                resolved_project_id: "local".into(),
                resolved_tenant_id: "local".into(),
                key_kind: "normal".into(),
                public_key_prefix: "sk-gw".into(),
                display_name: "offline smoke".into(),
                expires_at: None,
                bundle_ids: vec![],
                metadata: Some(metadata),
            },
        )
        .await
        .unwrap()
        .token
        .unwrap();
    (state, key)
}

async fn exercise(real_client: bool) {
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let upstream = Router::new().fallback(move |uri: axum::http::Uri, Json(body): Json<Value>| {
        calls.fetch_add(1, Ordering::SeqCst);
        async move {
            assert_eq!(uri.path(), CHAT);
            mock_chat(body).await
        }
    });
    let (base, upstream_task) = listen(upstream).await;
    #[cfg(windows)]
    let tmp = client_scratch();
    #[cfg(not(windows))]
    let tmp = std::env::temp_dir();
    let root = tmp.join(format!("cursor-local-auto-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root).unwrap();
    let (state, key) = isolated_state(&root, doc(&base), None).await;
    let mut router = build_router(state.clone());
    if real_client {
        router = router.layer(axum::middleware::from_fn(ingress::observe));
    }
    let (gateway, gateway_task) = listen(router).await;
    if real_client {
        codex::check(&gateway, &key, &root, AUTO).await;
        assert_eq!(count.load(Ordering::SeqCst), 0);
        codex::check(&gateway, &key, &root, FIXTURE).await;
        assert_eq!(count.load(Ordering::SeqCst), 1);
        ingress::check_audits(&state).await;
        gateway_task.abort();
        upstream_task.abort();
        let _ = tokio::join!(gateway_task, upstream_task);
        return;
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap();
    let chat = |model: &str| json!({"model":model,"messages":[{"role":"user","content":receipt::QUESTION}]});
    let resp = |model: &str| json!({"model":model,"input":receipt::QUESTION,"store":false});
    let post = |path: &str, body: Value| {
        client
            .post(format!("{gateway}{path}"))
            .bearer_auth(&key)
            .json(&body)
    };
    let no_key = client
        .post(format!("{gateway}{RESP}"))
        .json(&resp(AUTO))
        .send()
        .await
        .unwrap();
    assert_eq!(no_key.status().as_u16(), 401);
    // Public tests listen only on loopback. Inject an untrusted TCP peer at
    // Axum's transport boundary rather than treating X-Forwarded-For as proof.
    use tower::ServiceExt;
    let mut nonlocal = axum::http::Request::post(RESP)
        .header("authorization", format!("Bearer {key}"))
        .header("content-type", "application/json")
        .body(axum::body::Body::from(resp(AUTO).to_string()))
        .unwrap();
    nonlocal.extensions_mut().insert(axum::extract::ConnectInfo(
        "203.0.113.41:1234".parse::<std::net::SocketAddr>().unwrap(),
    ));
    let denied = Box::pin(build_router(state.clone()).oneshot(nonlocal))
        .await
        .unwrap();
    assert!(matches!(denied.status().as_u16(), 403 | 503));
    let mut disabled = vec![(CHAT, chat(AUTO)), (RESP, resp(AUTO))];
    for (path, mut body) in disabled.clone() {
        body["stream"] = json!(true);
        disabled.push((path, body));
    }
    for (path, mut body) in disabled {
        body["cursor_local_enabled"] = json!(true);
        body["executable"] = json!("unusable-synthetic-value");
        let reply = post(path, body)
            .header("x-forwarded-for", "203.0.113.41")
            .send()
            .await
            .unwrap();
        let status = reply.status().as_u16();
        let text = reply.text().await.unwrap();
        assert_eq!(status, 503, "{text}");
        assert!(text.contains("cursor_local_auto_disabled"), "{text}");
    }
    for (path, body) in [
        (CHAT, chat("cursor-local/composer")),
        (
            CHAT,
            json!({"model":AUTO,"messages":[{"role":"tool","tool_call_id":"call_synthetic","content":"result"}]}),
        ),
        (
            RESP,
            json!({"model":AUTO,"input":"hello","tools":[{"type":"function","name":"noop","parameters":{"type":"object"}}]}),
        ),
        (
            RESP,
            json!({"model":AUTO,"input":[{"type":"function_call_output","call_id":"call_synthetic","output":"result"}]}),
        ),
        (
            RESP,
            json!({"model":AUTO,"input":"next","previous_response_id":"resp_local","store":false}),
        ),
        (
            RESP,
            json!({"model":AUTO,"input":"next","previous_response_id":"resp_gw_foreign","store":true}),
        ),
        (
            "/v1/messages",
            json!({"model":AUTO,"messages":[{"role":"user","content":"hi"}],"max_tokens":8}),
        ),
    ] {
        let reply = post(path, body).send().await.unwrap();
        let status = reply.status().as_u16();
        let text = reply.text().await.unwrap();
        assert_eq!(status, 400, "{path}: {text}");
        assert!(text.contains("cursor_local_unsupported"), "{path}: {text}");
    }
    for (extra, status, reason) in [
        (
            json!({"instructions":"single-turn context"}),
            400,
            "single user message",
        ),
        (
            json!({"instructions":"single-turn context","tools":[{"type":"function","name":"noop","parameters":{"type":"object"}}]}),
            400,
            "tools or tool results",
        ),
        (
            json!({"tools":[],"tool_choice":"none"}),
            503,
            "dispatch is disabled",
        ),
        (
            json!({"tools":[],"tool_choice":"auto","conversation":null}),
            503,
            "dispatch is disabled",
        ),
        (
            json!({"tool_choice":"required"}),
            400,
            "tools or tool results",
        ),
        (
            json!({"user":"synthetic-user"}),
            400,
            "explicit user/session routing",
        ),
        (
            json!({"previous_response_id":"resp_synthetic"}),
            400,
            "stored or continued sessions",
        ),
        (
            json!({"input":[{"role":"user","content":"first"},{"role":"assistant","content":"reply"},{"role":"user","content":"next"}]}),
            400,
            "single user message",
        ),
    ] {
        let mut body = resp(AUTO);
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let reply = post(RESP, body).send().await.unwrap();
        assert_eq!(reply.status().as_u16(), status);
        assert!(
            reply.text().await.unwrap().contains(reason),
            "wrong reason: expected {reason}"
        );
    }
    assert_eq!(count.load(Ordering::SeqCst), 0);
    for (path, base) in [(CHAT, chat(FIXTURE)), (RESP, resp(FIXTURE))] {
        for stream in [false, true] {
            let mut body = base.clone();
            body["stream"] = json!(stream);
            let reply = post(path, body).send().await.unwrap();
            let status = reply.status().as_u16();
            let text = reply.text().await.unwrap();
            assert_eq!(status, 200, "{path}: {text}");
            if !stream {
                let wire: Value = serde_json::from_str(&text).unwrap();
                let ptr = if path == CHAT {
                    "/choices/0/message/content"
                } else {
                    "/output/0/content/0/text"
                };
                assert_eq!(
                    wire.pointer(ptr).and_then(Value::as_str),
                    Some("323"),
                    "{text}"
                );
            } else {
                let data: Vec<_> = text
                    .lines()
                    .filter_map(|l| l.strip_prefix("data: "))
                    .collect();
                if path == CHAT {
                    assert_eq!(data.last(), Some(&"[DONE]"), "{text}");
                    let frames: Vec<Value> = data[..data.len() - 1]
                        .iter()
                        .map(|s| serde_json::from_str(s).unwrap())
                        .collect();
                    let deltas: Vec<_> = frames
                        .iter()
                        .filter_map(|f| f["choices"][0]["delta"]["content"].as_str())
                        .filter(|s| !s.is_empty())
                        .collect();
                    assert_eq!(deltas, ["323"]);
                    assert_eq!(
                        frames.last().unwrap()["choices"][0]["finish_reason"],
                        "stop"
                    );
                } else {
                    let frames: Vec<Value> = data
                        .iter()
                        .filter(|s| **s != "[DONE]")
                        .map(|s| serde_json::from_str(s).unwrap())
                        .collect();
                    let deltas: Vec<_> = frames
                        .iter()
                        .filter(|f| f["type"] == "response.output_text.delta")
                        .map(|f| f["delta"].as_str().unwrap())
                        .collect();
                    assert_eq!(deltas, ["323"], "{text}");
                    assert_eq!(
                        frames.last().unwrap()["type"],
                        "response.completed",
                        "{text}"
                    );
                    assert_eq!(frames.last().unwrap()["response"]["status"], "completed");
                }
            }
        }
    }
    assert_eq!(count.load(Ordering::SeqCst), 4);
    gateway_task.abort();
    upstream_task.abort();
    let _ = tokio::join!(gateway_task, upstream_task);
}

#[cfg(windows)]
pub(super) fn client_scratch() -> std::path::PathBuf {
    // Keep child CLI workspaces outside the checkout's project configuration and .env.
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = checkout.parent().unwrap().join(".tmp/Gateway");
    std::fs::create_dir_all(&root).unwrap();
    assert_eq!(
        root.canonicalize().unwrap(),
        checkout
            .parent()
            .unwrap()
            .canonicalize()
            .unwrap()
            .join(".tmp/Gateway")
    );
    root
}

#[test]
fn public_tcp_gateway_denies_real_lane_and_exercises_offline_control() {
    run(false);
}

#[test]
#[ignore = "explicit pinned Codex client; isolated local denial and separate mock control"]
fn actual_codex_client_denied_without_dispatch_and_receives_offline_control() {
    run(true);
}

fn run(real_client: bool) {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(exercise(real_client));
        })
        .unwrap()
        .join()
        .unwrap();
}
