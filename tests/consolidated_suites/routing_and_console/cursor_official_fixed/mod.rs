//! Operator-only, one-question acceptance. No production model, route switch or fake success.
mod cli;
mod sdk_metadata;

use super::cursor_local_auto::{isolated_state, listen};
use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{HeaderMap, StatusCode},
    middleware::{from_fn, Next},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

const MODEL: &str = "operator-cursor-auto-fixed-probe";
const QUESTION: &str = "Return only the value of 17 times 19.";
const PATH: &str = "/v1/responses";
const BILLING: &str = "GATEWAY_CURSOR_FIXED_PROBE_BILLING";
fn body() -> Value {
    json!({"model":MODEL,"input":QUESTION,"store":false,"stream":false})
}

async fn ingress(req: Request, next: Next) -> Response {
    if req.method() != "POST" || req.uri().path_and_query().map(|p| p.as_str()) != Some(PATH) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let (parts, data) = req.into_parts();
    let Ok(bytes) = to_bytes(data, 1024).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    // Match exact bytes: duplicate keys, extra instructions, tools, sessions and even an
    // alternate serialization cannot trigger this manual one-request acceptance fixture.
    if bytes.as_ref() != body().to_string().as_bytes() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Mode {
    Preflight,
    Live,
    OfflineCliFailure,
    SdkLocalCheck,
    SdkMetadata,
}

fn cli_failure() -> Response {
    // Delivery is unknown. 502 would cause the ordinary text pipeline to retry
    // this peer and surface the replay guard's 409 instead of the real failure.
    (StatusCode::FAILED_DEPENDENCY, Json(json!({"error":{
        "code":"cursor_cli_failed","message":"Official CLI did not return a verified result; do not retry."
    }}))).into_response()
}

async fn exercise(mode: Mode) {
    let root = Path::new("C:/Users/Public/nas_home/AI/GameEditor/linshi")
        .join(format!("cursor-fixed-proof-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root).unwrap();
    let sdk = matches!(mode, Mode::SdkLocalCheck | Mode::SdkMetadata);
    let profile = (!sdk && mode != Mode::OfflineCliFailure).then(|| {
        let fresh = cli::Profile::new(&root).expect("could not prepare official CLI");
        Arc::new(if mode == Mode::Live {
            let id = std::env::var("GATEWAY_CURSOR_FIXED_TRUST_ID")
                .expect("manually confirm the candidate and verify sibling rejection first");
            fresh
                .with_confirmed_workspace(&id)
                .expect("confirmed workspace unavailable")
        } else {
            fresh
        })
    });
    if mode == Mode::Live {
        profile
            .as_ref()
            .unwrap()
            .check_live_host()
            .await
            .expect("offline host check failed before account access or dispatch");
    }
    let provider_key = uuid::Uuid::new_v4().to_string();
    let expected_auth = format!("Bearer {provider_key}");
    let admitted = Arc::new(AtomicBool::new(false));
    let checked = Arc::new(AtomicBool::new(false));
    let sent = Arc::new(AtomicBool::new(false));
    let (once, preflight, model_started) = (admitted.clone(), checked.clone(), sent.clone());
    // Use the ordinary Responses -> Chat bridge, not a Codex-native upstream profile.
    let fixed_chat = neuro_gateway::protocol::openai::pack_openai(
        &neuro_gateway::protocol::responses::normalize_responses(body()).unwrap(),
        MODEL,
        false,
    );
    let peer = Router::new().route(
        "/v1/chat/completions",
        post(move |headers: HeaderMap, Json(wire): Json<Value>| {
            let expected = expected_auth.clone();
            let fixed_chat = fixed_chat.clone();
            let (once, checked, sent, profile) = (
                once.clone(),
                preflight.clone(),
                model_started.clone(),
                profile.clone(),
            );
            async move {
                if headers.get("authorization").and_then(|v| v.to_str().ok()) != Some(&expected) {
                    return StatusCode::UNAUTHORIZED.into_response();
                }
                if wire != fixed_chat {
                    return StatusCode::BAD_REQUEST.into_response();
                }
                if once.swap(true, Ordering::SeqCst) {
                    return StatusCode::CONFLICT.into_response();
                }
                if sdk {
                    // No CLI action and no inference. This gate returns an actual local failure.
                    let observed = sdk_metadata::check(mode == Mode::SdkMetadata).await;
                    checked.store(observed, Ordering::SeqCst);
                    return StatusCode::FAILED_DEPENDENCY.into_response();
                }
                let Some(profile) = profile else {
                    return cli_failure();
                };
                if let Err(e) = profile.preflight().await {
                    eprintln!("Preflight: {e}");
                    return StatusCode::FORBIDDEN.into_response();
                }
                checked.store(true, Ordering::SeqCst);
                if mode == Mode::Preflight {
                    return StatusCode::PRECONDITION_FAILED.into_response();
                }
                // No request fields or HTTP bearer/headers cross this boundary. No retry after entry.
                let result = profile.fixed_question().await;
                sent.store(
                    profile.question_started.load(Ordering::SeqCst),
                    Ordering::SeqCst,
                );
                match result {
                    Ok(text) => Json(
                        neuro_gateway::protocol::openai::build_chat_completions_success(
                            "resp_operator_probe",
                            0,
                            MODEL,
                            &text,
                            None,
                            &[],
                            Some("stop"),
                        ),
                    )
                    .into_response(),
                    Err(e) => {
                        eprintln!("Official CLI: {e}");
                        cli_failure()
                    }
                }
            }
        }),
    );
    let (base, worker) = listen(peer).await;
    let routes = json!({"providers":[{"id":"canary","base_url":format!("{base}/v1"),
        "api_key":provider_key,"chat_completions_path":"/chat/completions","supported_models":[MODEL]}],
        "model_routes":[{"pattern":MODEL,"provider_ids":["canary"]}]});
    let timeout = if mode == Mode::SdkMetadata { 780 } else { 195 };
    let (state, key) = isolated_state(&root, routes, Some(timeout)).await;
    let router = neuro_gateway::http::router::build_router(state.clone()).layer(from_fn(ingress));
    let (gw, server) = listen(router).await;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(timeout + 5))
        .build()
        .unwrap();
    let request = |v: Value| {
        client
            .post(format!("{gw}{PATH}"))
            .bearer_auth(&key)
            .header("content-type", "application/json")
            .body(v.to_string())
            .send()
    };
    let mut with_tools = body();
    with_tools["tools"] = json!([{"type":"function","name":"synthetic"}]);
    assert_eq!(
        request(with_tools).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );
    assert!(!admitted.load(Ordering::SeqCst));
    let reply = request(body()).await.expect("loopback Gateway unreachable");
    let status = reply.status();
    assert!(
        admitted.load(Ordering::SeqCst),
        "request did not reach the fixed official peer"
    );
    assert_eq!(
        checked.load(Ordering::SeqCst),
        mode != Mode::OfflineCliFailure,
        "operator preflight did not produce its expected safe receipt"
    );
    if mode != Mode::Live || status == StatusCode::OK {
        assert_eq!(sent.load(Ordering::SeqCst), mode == Mode::Live);
    }
    let audits = state
        .local_runtime
        .as_ref()
        .unwrap()
        .list_audits(&Default::default())
        .await
        .unwrap();
    assert_eq!(audits.len(), 1);
    let row = &audits[0];
    let (terminal, upstream) = match mode {
        Mode::Live if status == StatusCode::OK => ("completed", 200),
        Mode::Preflight => ("failed", 412),
        Mode::OfflineCliFailure | Mode::Live | Mode::SdkLocalCheck | Mode::SdkMetadata => {
            ("failed", 424)
        }
    };
    assert_eq!(i32::from(status.as_u16()), upstream);
    assert_eq!(row.status, terminal);
    assert_eq!(row.upstream_status, Some(upstream));
    assert_eq!(row.requested_model.as_deref(), Some(MODEL));
    assert_eq!(row.provider_account_id.as_deref(), Some("canary"));
    assert_eq!(row.route_trace.as_ref().unwrap()["routeAttemptCount"], 1);
    eprintln!("Fixed probe: preflight_receipt={} gateway_http={} peer_http={upstream} audit={terminal} gateway_attempts=1 official_cli_attempts={}",
        checked.load(Ordering::SeqCst),status.as_u16(), usize::from(sent.load(Ordering::SeqCst)));
    if mode == Mode::Live {
        assert_eq!(status, StatusCode::OK, "no verified answer; do not retry");
        let answer: Value = reply.json().await.unwrap();
        assert!(
            answer["status"] == "completed"
                && answer.pointer("/output/0/content/0/text") == Some(&json!("323"))
        );
        eprintln!("Official fixed probe: verified Auto result, Responses completed, text=323");
    }
    server.abort();
    worker.abort();
    let _ = tokio::join!(server, worker);
}

fn run(mode: Mode) {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(exercise(mode));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
#[ignore = "official account metadata only, no model invocation"]
fn operator_preflight_without_inference() {
    run(Mode::Preflight)
}

#[test]
fn failed_official_dependency_is_terminal_without_local_replay() {
    run(Mode::OfflineCliFailure);
}

#[test]
#[ignore = "pinned public SDK, no login, no inference"]
fn operator_sdk_local_check_without_account() {
    run(Mode::SdkLocalCheck)
}

#[test]
#[ignore = "browser approval for a ten-minute SDK credential; metadata only, no inference"]
fn operator_sdk_account_metadata_without_inference() {
    run(Mode::SdkMetadata)
}

#[tokio::test]
#[ignore = "pinned real Windows helper; offline, no account or inference"]
async fn offline_pinned_windows_helper_reports_no_filesystem_isolation() {
    let root = Path::new("C:/Users/Public/nas_home/AI/GameEditor/linshi").join(format!(
        "cursor-fixed-sandbox-check-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir(&root).unwrap();
    let profile = cli::Profile::new(&root).unwrap();
    assert_eq!(
        profile.check_live_host().await,
        Err("sandbox_platform_unsupported")
    );
    assert!(!profile.question_started.load(Ordering::SeqCst));
    assert_eq!(
        profile.check_local_sandbox().await,
        Err("windows_sandbox_no_filesystem")
    );
}

#[test]
#[ignore = "one real call; explicit current personal billing verification required"]
fn operator_one_live_fixed_question() {
    assert!(
        matches!(
            std::env::var(BILLING).as_deref(),
            Ok("verified-personal-legacy-hobby" | "verified-personal-free-no-credit-no-topup")
        ),
        "verify the CLI account's personal workspace and current no-charge billing boundary first"
    );
    run(Mode::Live)
}

#[test]
fn receipt_rejects_unknown_model_tool_cross_session_and_truncation() {
    let init = json!({"type":"system","subtype":"init","model":"Auto","session_id":"a"});
    let end = json!({"type":"result","subtype":"success","is_error":false,"result":"323","session_id":"a"});
    let collect = |frames: Vec<Value>| {
        cli::verified_answer(
            frames
                .into_iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join("\n")
                .as_bytes(),
        )
    };
    assert_eq!(collect(vec![init.clone(), end.clone()]).unwrap(), "323");
    for (field, replacement) in [
        ("session_id", "b"),
        ("result", "other"),
        ("subtype", "error"),
        ("type", "tool_call"),
    ] {
        let mut bad = end.clone();
        bad[field] = json!(replacement);
        assert!(collect(vec![init.clone(), bad]).is_err());
    }
    let mut paid = init.clone();
    paid["model"] = json!("other");
    assert!(collect(vec![paid, end.clone()]).is_err());
    assert!(collect(vec![init.clone()]).is_err());
    assert!(collect(vec![init, end.clone(), end]).is_err());
}
