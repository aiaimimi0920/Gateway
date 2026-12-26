use super::*;
use axum::{
    extract::OriginalUri,
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

#[test]
fn codex_catalog_ultrafast_is_not_fast_or_ultra_and_conflicts_fail_closed() {
    use capabilities::{Capabilities, ASTRA};
    use serde_json::json;
    let mut entry = json!({"slug":"gpt-6.1-sol","visibility":"list","additional_speed_tiers":["ultrafast"],
        "service_tiers":[{"id":"ultrafast"}],"context_window":1000,"auto_compact_token_limit":2000,
        "effective_context_window_percent":101,"supports_reasoning_summaries":false,"default_reasoning_summary":"auto"});
    let caps = Capabilities::project(&entry).unwrap();
    assert_eq!(caps.fast, Some(false));
    assert_eq!(caps.ultrafast, Some(true));
    assert!(caps.details.auto_compact_token_limit.is_none());
    assert!(caps.details.effective_context_window_percent.is_none());
    assert!(caps.details.default_reasoning_summary.is_none());
    assert_ne!(caps.with_official_defaults(ASTRA).ultrafast, Some(true));
    entry["service_tiers"] = json!([{"id":"priority"}]);
    assert_eq!(
        Capabilities::project(&entry).unwrap().ultrafast,
        Some(false)
    );
}

#[test]
fn codex_catalog_modes_accept_seven_levels_and_fail_closed_on_negative_evidence() {
    use capabilities::{Capabilities, Effort, ASTRA};
    use serde_json::json;
    let mut entry = json!({"slug":ASTRA,"visibility":"list","default_reasoning_level":"high",
        "supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"},
        {"effort":"xhigh"},{"effort":"max"},{"effort":"ultra"},{"effort":"persistent"}],
        "additional_speed_tiers":["fast"],"service_tiers":[{"id":"priority","description":"private"}],
        "minimal_client_version":"0.180.0","secret":"private"});
    let caps = Capabilities::project(&entry).unwrap();
    assert_eq!(caps.efforts.as_ref().unwrap().len(), 7);
    assert_eq!(caps.default_effort, Some(Effort::High));
    assert_eq!(caps.fast, Some(true));
    assert_eq!(caps.minimal_client_version.as_deref(), Some("0.180.0"));
    assert!(!serde_json::to_string(&caps).unwrap().contains("private"));
    for (id, expected) in [("fast", true), ("ultrafast", false), ("Fast", false)] {
        entry["service_tiers"] = json!([{"id":id}]);
        assert_eq!(Capabilities::project(&entry).unwrap().fast, Some(expected));
    }
    entry["service_tiers"] = json!([{"id":"fast"}]);
    entry["additional_speed_tiers"] = json!([]);
    assert_eq!(Capabilities::project(&entry).unwrap().fast, Some(false));
    entry["additional_speed_tiers"] = json!(["fast"]);
    entry["minimal_client_version"] = json!("private");
    entry["service_tiers"] = json!([]);
    for levels in [json!([]), json!(null), json!([{"effort":"future"}])] {
        entry["supported_reasoning_levels"] = levels;
        let caps = Capabilities::project(&entry)
            .unwrap()
            .with_official_defaults(ASTRA);
        assert_eq!(caps.efforts, Some(vec![]));
        assert_eq!(caps.fast, Some(false));
    }
    for denied in [
        json!({"slug":ASTRA,"visibility":"hide"}),
        json!({"slug":ASTRA,"visibility":"list","supported_in_api":false}),
    ] {
        let caps = Capabilities::project(&denied)
            .unwrap()
            .with_official_defaults(ASTRA);
        assert_eq!(caps.efforts, Some(vec![]));
        assert_eq!(caps.fast, Some(false));
    }
    let old: Capabilities = serde_json::from_value(json!({"details":{}})).unwrap();
    assert_eq!(old.clone().with_official_defaults("not-astra").fast, None);
    assert_eq!(old.with_official_defaults(ASTRA).fast, Some(true));
}

#[test]
fn catalog_projection_is_bounded_exact_and_does_not_retain_native_prompts() {
    use serde_json::json;
    let body = json!({"models":[
        {"slug":"new", "visibility":"list", "input_modalities":["text"], "context_window":1000,
         "base_instructions":"private", "model_messages":"private", "support_verbosity":false,
         "supported_reasoning_levels":[{"effort":"low","description":"private"}],"default_reasoning_level":"low"},
        {"slug":"new", "visibility":"list", "input_modalities":["text","image"]},
        {"slug":"hidden", "visibility":"hide", "context_window":100},
        {"slug":"blocked", "visibility":"list", "supported_in_api":false,"context_window":100},
        {"slug":"gpt-6-astra", "visibility":"list", "input_modalities":["text","audio"]},
        {"slug":"bad", "visibility":"list", "input_modalities":["text","private"],"max_output_tokens":-1,
         "context_window":100000001, "max_context_window":"100", "support_verbosity":"true",
         "supported_reasoning_levels":[{"effort":"private"}], "default_reasoning_level":"private"},
        {"slug":"inconsistent", "visibility":"list", "context_window":200,"max_context_window":100,
         "input_modalities":["text","text"],"supported_reasoning_levels":[{"effort":"low"},{"effort":"low"}]},
        {"slug":"partial", "visibility":"list", "input_modalities":["image"],"supports_parallel_tool_calls":false,
         "supported_reasoning_levels":[]},
    ]});
    let snapshot =
        || serde_json::to_value(parse(&body, "private", "v".into()).unwrap().capabilities).unwrap();
    let first = snapshot();
    assert_eq!(first, snapshot());
    assert!(!first.to_string().contains("private"));
    assert_eq!(
        first["models"],
        json!({
            "new":{"details":{"input_modalities":["text"],"context_window":1000,"support_verbosity":false},
                "efforts":["low"],"default_effort":"low"},
            "gpt-6-astra":{"details":{"input_modalities":["text"]}},
            "bad":{"details":{},"efforts":[]},
            "inconsistent":{"details":{},"efforts":[]},
            "partial":{"details":{"supports_parallel_tool_calls":false},"efforts":[]}
        })
    );
    assert!(parse(
        &json!({"models":vec![json!({"slug":"x"});2049]}),
        "private",
        "v".into()
    )
    .is_err());
}

#[tokio::test]
async fn latest_version_drives_catalog_only_and_preserves_metadata() {
    let app = Router::new()
        .route(
            "/latest",
            get(|headers: HeaderMap| async move {
                assert!(!headers.contains_key("authorization"));
                assert!(!headers.contains_key("chatgpt-account-id"));
                assert!(!headers.contains_key("cookie"));
                Json(serde_json::json!({"name":"@openai/codex","version":"9.42.1"}))
            }),
        )
        .route(
            "/next",
            get(|| async { Json(serde_json::json!({"name":"@openai/codex","version":"9.43.0"})) }),
        )
        .route(
            "/backend-api/codex/models",
            get(
                |headers: HeaderMap, OriginalUri(uri): OriginalUri| async move {
                    assert_eq!(uri.path(), "/backend-api/codex/models");
                    let version = uri
                        .query()
                        .unwrap()
                        .strip_prefix("client_version=")
                        .unwrap();
                    assert!(["9.42.1", "9.43.0"].contains(&version));
                    assert_eq!(headers["chatgpt-account-id"], "fixture-account");
                    assert_eq!(headers["authorization"], "Bearer fixture-token");
                    assert_eq!(headers["originator"], "codex_cli_rs");
                    assert_eq!(
                        headers["user-agent"],
                        format!("codex_cli_rs/{version} (Windows; x86_64) (model-catalog-refresh)")
                    );
                    Json(serde_json::json!({"requested_version":version,"models":[
                        {"slug":"normal","visibility":"list","supported_in_api":true},
                        {"slug":"hidden","visibility":"hide","supported_in_api":false},
                        {"slug":"normal"}
                    ]}))
                },
            ),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = rquest::Client::builder().no_proxy().build().unwrap();
    for (path, expected) in [("latest", "9.42.1"), ("next", "9.43.0")] {
        let (version, body) = body_from_endpoints(
            &client,
            &format!("http://{address}/{path}"),
            &format!("http://{address}/backend-api/codex"),
            "fixture-token",
            "fixture-account",
        )
        .await
        .unwrap();
        assert_eq!(version, expected);
        assert_eq!(body["requested_version"], expected);
        let models =
            serde_json::to_value(parse(&body, "fixture-account", version).unwrap().models).unwrap();
        assert_eq!(models.as_array().unwrap().len(), 2);
        assert_eq!(models[1]["visibility"], "hide");
        assert_eq!(models[1]["supported_in_api"], false);
    }
    assert_eq!(super::super::VERSION, "0.155.1");
    assert!(super::super::USER_AGENT.contains("0.155.1"));
    task.abort();
    let _ = task.await;
}

#[tokio::test]
async fn latest_failure_never_sends_credentials_or_falls_back_and_redirects_are_not_followed() {
    let hits = Arc::new(AtomicUsize::new(0));
    let target_hits = hits.clone();
    let catalog_hits = Arc::new(AtomicUsize::new(0));
    let redirected_catalog_hits = catalog_hits.clone();
    let app = Router::new()
        .route(
            "/latest",
            get(|| async { Json(serde_json::json!({"name":"@openai/codex","version":"9.42.1"})) }),
        )
        .route(
            "/bad-version",
            get(|| async {
                Json(serde_json::json!({"name":"@openai/codex","version":"9.42.1-alpha"}))
            }),
        )
        .route(
            "/wrong-package",
            get(|| async { Json(serde_json::json!({"name":"other","version":"9.42.1"})) }),
        )
        .route("/invalid-json", get(|| async { "not-json" }))
        .route(
            "/unavailable",
            get(|| async { StatusCode::SERVICE_UNAVAILABLE }),
        )
        .route("/oversized", get(|| async { "x".repeat(64 * 1024 + 1) }))
        .route(
            "/redirect",
            get(|| async { (StatusCode::FOUND, [("location", "/target")]) }),
        )
        .route(
            "/redirect-catalog/models",
            get(|| async move {
                redirected_catalog_hits.fetch_add(1, Ordering::SeqCst);
                (StatusCode::FOUND, [("location", "/target")])
            }),
        )
        .route(
            "/target",
            get(|| async move {
                target_hits.fetch_add(1, Ordering::SeqCst);
                Json(serde_json::json!({"models":[{"slug":"unexpected"}]}))
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = rquest::Client::builder().no_proxy().build().unwrap();
    for path in [
        "bad-version",
        "wrong-package",
        "invalid-json",
        "unavailable",
        "oversized",
        "redirect",
    ] {
        assert!(body_from_endpoints(
            &client,
            &format!("http://{address}/{path}"),
            &format!("http://{address}/redirect-catalog"),
            "fixture-token",
            "fixture-account",
        )
        .await
        .is_err());
    }
    assert_eq!(catalog_hits.load(Ordering::SeqCst), 0);
    assert!(body_from_endpoints(
        &client,
        &format!("http://{address}/latest"),
        &format!("http://{address}/redirect-catalog"),
        "fixture-token",
        "fixture-account",
    )
    .await
    .is_err());
    assert_eq!(catalog_hits.load(Ordering::SeqCst), 1);
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    task.abort();
    let _ = task.await;
}
