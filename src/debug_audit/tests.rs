use super::*;
use crate::{auth::session::AuthenticatedSession, pipeline::PipelineContext};
use axum::http::HeaderMap;
use bytes::Bytes;

pub(crate) fn test_root() -> PathBuf {
    let temp = std::env::temp_dir();
    #[cfg(windows)]
    let temp = windows_test_base(temp, std::env::var_os("LOCALAPPDATA").map(PathBuf::from));
    let root = temp.join(uuid::Uuid::new_v4().to_string());
    assert!(
        disk::valid_root(&root),
        "no eligible local Debug test directory"
    );
    root
}

// Windows Actions sets TEMP to D:\a\_temp. Use the runner user's local C: profile
// for the recorder only; never relax the production path checks or mutate TEMP.
#[cfg(windows)]
fn windows_test_base(temp: PathBuf, local: Option<PathBuf>) -> PathBuf {
    if disk::valid_root(&temp.join("debug-test")) {
        return temp;
    }
    local
        .expect("LOCALAPPDATA required when TEMP is outside C:")
        .join("Temp")
}

#[cfg(windows)]
#[test]
fn debug_audit_windows_runner_uses_local_profile_for_non_c_temp() {
    let runner = PathBuf::from(r"D:\a\_temp\gateway-release-temp");
    let profile = PathBuf::from(r"C:\Users\runner\AppData\Local");
    assert!(!disk::valid_root(&runner));
    let base = windows_test_base(runner, Some(profile.clone()));
    assert_eq!(base, profile.join("Temp"));
    assert!(disk::valid_root(&base));
    assert_eq!(windows_test_base(base.clone(), None), base);
}

async fn recorder() -> Arc<Hub> {
    let hub = Hub::new(test_root());
    hub.configure(Settings {
        enabled: true,
        ..Default::default()
    })
    .await
    .unwrap();
    hub
}

async fn begin(hub: &Arc<Hub>, id: &str, method: &str) -> Trace {
    let mut headers = HeaderMap::new();
    headers.insert("session-id", "lab".parse().unwrap());
    let t = Trace::start(hub, &headers, &"/v1/responses".parse().unwrap(), method).unwrap();
    let req = crate::protocol::openai::normalize_chat_completions(json!({
        "model":"demo","messages":[{"role":"user","content":"hello"}]
    }))
    .unwrap();
    let mut ctx = PipelineContext::new(req, None);
    ctx.request_audit_id = Some(id.to_owned());
    ctx.session = Some(AuthenticatedSession {
        project_id: "local".into(),
        tenant_id: "local".into(),
        user_id: None,
        credential_ref: None,
        scopes: vec![],
        api_key_id: None,
        user_credential_id: None,
        access_key_id: Some("lab-key".into()),
        access_key_kind: None,
    });
    scope(Some(t.clone()), async { bind(&ctx) }).await;
    t
}
async fn drain(hub: &Arc<Hub>) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let status = hub.status().await.unwrap();
            if status["pending"] == 0 {
                return status;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn default_off_clear_and_reopen() {
    let dir = test_root();
    let hub = Hub::new(dir.clone());
    assert!(!dir.exists());
    let status = hub.status().await.unwrap();
    assert_eq!(status["active"], false);
    let settings = Settings {
        enabled: true,
        model: "demo".into(),
        ..Default::default()
    };
    let s = hub.configure(settings).await.unwrap();
    assert_eq!(s["active"], true);
    let generation = s["generation"].as_u64().unwrap();
    let cleared = hub.clear(generation).await.unwrap();
    assert_eq!(cleared["active"], true);
    assert!(hub.clear(generation).await.is_err());
    drop(hub);
    let status = Hub::new(dir).status().await.unwrap();
    assert_eq!(status["settings"]["model"], "demo");
    assert_eq!(status["active"], false);
}

#[tokio::test]
async fn clear_barrier_and_scope() {
    let hub = recorder().await;
    let request = |hub: &Arc<Hub>| {
        Trace::start(
            hub,
            &HeaderMap::new(),
            &"/v1/responses".parse().unwrap(),
            "POST",
        )
    };
    let held = begin(&hub, "held", "POST").await;
    drop(begin(&hub, "old", "POST").await);
    let status = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let status = hub.status().await.unwrap();
            if status["pending"] == 1 {
                break status;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status["count"], 1);
    drop(begin(&hub, "queued", "POST").await);
    let cleared = hub
        .clear(status["generation"].as_u64().unwrap())
        .await
        .unwrap();
    let new = begin(&hub, "new", "POST").await;
    held.data("entry", Bytes::from_static(b"late"));
    drop(held);
    hub.configure(Settings::default()).await.unwrap();
    assert!(request(&hub).is_none());
    new.data(
        "entry",
        Bytes::from_static(br#"{"input":"private-code-123"}"#),
    );
    drop(new);
    assert_eq!(drain(&hub).await["count"], 1);
    let old = hub.detail("old".into(), None, true).await.unwrap();
    assert_eq!(old, json!({"state":"cleared"}));
    let manifest = hub.detail("new".into(), None, false).await.unwrap();
    assert_eq!(manifest["state"], "partial");
    assert!(!manifest.to_string().contains("private-code-123"));
    let disk = std::fs::read(hub.root.join("audit.sqlite3")).unwrap();
    assert!(!String::from_utf8_lossy(&disk).contains("private-code-123"));
    let second = hub
        .clear(cleared["generation"].as_u64().unwrap())
        .await
        .unwrap();
    assert_eq!(
        hub.clear(second["generation"].as_u64().unwrap())
            .await
            .unwrap()["count"],
        0
    );
    for settings in [
        Settings {
            model: "different".into(),
            ..Default::default()
        },
        Settings {
            session: "different".into(),
            ..Default::default()
        },
        Settings {
            key_id: "different".into(),
            ..Default::default()
        },
        Settings {
            provider: "different".into(),
            ..Default::default()
        },
    ] {
        hub.configure(Settings {
            enabled: true,
            ..settings
        })
        .await
        .unwrap();
        drop(begin(&hub, "filtered", "POST").await);
    }
    assert_eq!(drain(&hub).await["count"], 0);
    for settings in [
        Settings {
            protocol: "messages".into(),
            ..Default::default()
        },
        Settings {
            end_ms: Some(now()),
            ..Default::default()
        },
        Settings {
            start_ms: Some(now() + 60_000),
            ..Default::default()
        },
    ] {
        hub.configure(Settings {
            enabled: true,
            ..settings
        })
        .await
        .unwrap();
        assert!(request(&hub).is_none());
    }
}

#[tokio::test]
async fn capacity_backpressure_and_rotation() {
    let hub = recorder().await;
    hub.configure(Settings {
        enabled: true,
        max_mib: 1,
        ..Default::default()
    })
    .await
    .unwrap();
    let t = begin(&hub, "large", "POST").await;
    t.data("entry", vec![b'x'; 1 << 20].into());
    drop(t);
    let status = drain(&hub).await;
    assert_eq!(status["warning"], "capacity_reached");
    assert_eq!(status["active"], false);
    assert_eq!(status["count"], 0);
    hub.configure(Settings {
        enabled: true,
        ..Default::default()
    })
    .await
    .unwrap();
    let permits = hub.budget.try_acquire_many(128 << 20).unwrap();
    drop(begin(&hub, "limited", "POST").await);
    drop(permits);
    assert_eq!(drain(&hub).await["warning"], "capture_budget_exhausted");
    let info = hub.detail("limited".into(), None, true).await.unwrap();
    assert_eq!(info["state"], "partial");
    let db = hub.store.get().unwrap();
    db.age_for_test().await;
    db.rotate(&hub).await.unwrap();
    assert_eq!(
        hub.detail("limited".into(), None, true).await.unwrap(),
        json!({"state":"expired"})
    );
}

#[tokio::test]
async fn ws_order_retry_and_disconnect() {
    let hub = recorder().await;
    let t = begin(&hub, "socket", "WS").await;
    let input = Bytes::from_static(br#"{"input":[{"type":"compaction"}]}"#);
    t.data("entry", input.clone());
    for attempt in 1..=2 {
        t.event("route", json!({"account":attempt}), Bytes::new());
        t.event("send_start", json!({"provider":"mock"}), Bytes::new());
        t.data("plan", input.clone());
        if attempt == 1 {
            t.event("wire", json!({"method":"WS"}), input.clone());
            t.data(
                "upstream",
                Bytes::from_static(br#"{"type":"response.created"}"#),
            );
            t.data(
                "upstream",
                Bytes::from_static(
                    br#"{"type":"response.completed","response":{"usage":{"cached_tokens":0}}}"#,
                ),
            );
        }
        t.event(
            "attempt_result",
            json!({"retry":attempt == 2}),
            Bytes::new(),
        );
    }
    t.data(
        "client",
        Bytes::from_static(br#"{"type":"response.created"}"#),
    );
    drop(t);
    drain(&hub).await;
    let meta = hub.detail("socket".into(), None, true).await.unwrap();
    assert_eq!(meta["attempts"], 2);
    assert_eq!(meta["observedSends"], 1);
    assert!(meta["comparison"]["candidates"]
        .to_string()
        .contains("retry_observed"));
    assert!(meta["issues"].to_string().contains("attempt_without_wire"));
    assert_eq!(meta["state"], "partial");
    assert!(meta["issues"]
        .to_string()
        .contains("websocket_missing_terminal"));
    assert!(meta["issues"]
        .to_string()
        .contains("attempt_without_response"));
    assert!(meta["comparison"]["finalUpstreamRead"].is_null());
    assert!(!meta["comparison"]["candidates"]
        .to_string()
        .contains("upstream_reported_zero"));
    let frames = meta["attachments"].as_array().unwrap();
    assert!(frames[3]["text"].as_str().unwrap().contains("created"));
    assert!(frames[4]["text"].as_str().unwrap().contains("completed"));
}

fn manifest(input: Value) -> Value {
    let segments = evidence::segments(&input).unwrap();
    let hash = evidence::digest(input.to_string().as_bytes());
    json!({"attempts":1,"session":"a","events":[{"stage":"route","meta":{"account":"one"}}],"stages":[
        {"stage":"entry","sha256":hash,"segments":segments},
        {"stage":"plan","attempt":1,"sha256":hash,"segments":segments},
        {"stage":"wire","attempt":1,"sha256":hash,"segments":segments},
        {"stage":"upstream","attempt":1,"usage":{"read":"zero","creation":"positive","readTokens":0}},
        {"stage":"client","usage":{"read":"zero","readTokens":0}}
    ]})
}
#[test]
fn prefix_evidence_is_not_causality() {
    let body = json!({"system":"a","tools":[{"function":{"parameters":{"type":"object"}}}],
        "input":[{"role":"user","content":"hello"}],"temperature":1,"prompt_cache_key":"lab"});
    let before = manifest(body.clone());
    let compare = |m: &Value| compare::report(m, Some(&before));
    let mut changed = body.clone();
    changed["input"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"function_call_output","output":"secret"}));
    assert_eq!(compare(&manifest(changed))["entry"]["kind"], "append");
    let mut changed = body.clone();
    changed["tools"][0]["function"]["parameters"]["type"] = json!("string");
    let schema = manifest(changed);
    assert_eq!(
        compare(&schema)["entry"]["firstBefore"],
        "tools[0].schema/function/parameters"
    );
    let mut mapped = before.clone();
    mapped["stages"][1] = schema["stages"][1].clone();
    mapped["stages"][2] = schema["stages"][2].clone();
    mapped["events"][0]["meta"]["account"] = json!("two");
    mapped["session"] = json!("b");
    let report = compare(&mapped);
    assert_eq!(report["firstChangedStage"], "plan");
    for reason in [
        "route_or_account_changed",
        "session_changed",
        "gateway_transformation_changed",
        "cache_creation_observed",
    ] {
        assert!(report["candidates"].to_string().contains(reason));
    }
    assert_eq!(report["cause"], "unknown");
    let mut compact = body;
    compact["system"] = json!("b");
    compact["input"][0] = json!({"type":"compaction"});
    let report = compare(&manifest(compact));
    assert_eq!(report["entry"]["firstBefore"], "system");
    assert!(report["candidates"]
        .to_string()
        .contains("explicit_compaction"));
    let mut serialized = before.clone();
    serialized["stages"][0]["sha256"] = json!("other");
    assert_eq!(compare(&serialized)["entry"]["kind"], "serialization_only");
}
