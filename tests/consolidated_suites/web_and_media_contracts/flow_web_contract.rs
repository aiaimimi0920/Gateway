//! Offline contracts with a separate, ignored read-only account acceptance.
use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use neuro_gateway::preset::get_builtin_preset;
use neuro_gateway::protocol::canonical::EndpointKind;
use neuro_gateway::routing::candidate::{ProviderAccountPayload, ProviderExecutionMode};
use serde_json::json;
use tower::ServiceExt;
#[path = "../../console_contract_support/mod.rs"]
mod support;

const PROBE: &str = "/v1/internal/gateway/console/providers/flow-pool/probe";

fn flow_fixture(key: &str) -> support::ConsoleStateFixture {
    let document = serde_json::from_value(json!({
        "providers":[
            {"id":"flow-pool","preset":"flow-web","base_url":"https://flow.google.com",
                "explicit_credentials_only":true,"supported_models":[],
                "call_flow":{"special_adapter":"flow_web","fingerprint_adapter":"session"},
                "credentials":[
                    {"id":"chosen","enabled":true,"runtime_state_object_key":key},
                    {"id":"paused","enabled":false,"runtime_state_object_key":key}
                ]},
            {"id":"other","preset":"producer","base_url":"https://www.flowmusic.app",
                "explicit_credentials_only":true,"credentials":[{"id":"music","api_key":"synthetic"}]}
        ],"model_routes":[],"aliases":{}
    })).unwrap();
    support::ConsoleStateFixture::new(document, true)
}

#[tokio::test]
async fn flow_web_credits_require_grant_exact_pool_and_no_conflicting_intent() {
    let f = flow_fixture("credential-runtime/flowmusic/other/http-session.json");
    let request = json!({"flowRead":"credits","credentialIds":["chosen"]});
    let ungranted =
        support::send_console_json(&f.state, Method::POST, PROBE, request, None, None).await;
    assert_eq!(ungranted.status(), StatusCode::FORBIDDEN);
    let grant = support::grant_console_secret_access(&f.state).await;
    for body in [
        json!({"flowRead":"credits"}),
        json!({"flowRead":"credits","credentialIds":["chosen","paused"]}),
        json!({"flowRead":"credits","credentialIds":["music"]}),
        json!({"flowRead":"projects","credentialIds":["chosen"],"prompt":"no"}),
        json!({"flowRead":"projects","credentialIds":["chosen"],"planId":"x"}),
        json!({"flowRead":"models","credentialIds":["chosen"],"model":"anything"}),
        json!({"flowRead":{"videos":"../project"},"credentialIds":["chosen"]}),
        json!({"flowRead":{"videos":"00000000-0000-0000-0000-000000000000"},"credentialIds":["chosen"]}),
        json!({"flowRead":{"videos":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","rpc":"other"},"credentialIds":["chosen"]}),
        json!({"flowRead":{"videos":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"},"credentialIds":["chosen","paused"]}),
        json!({"flowRead":{"video":{"projectId":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","mediaId":"../media"}},"credentialIds":["chosen"]}),
        json!({"flowRead":{"video":{"projectId":"invalid","mediaId":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"}},"credentialIds":["chosen"]}),
        json!({"flowRead":{"video":{"projectId":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","mediaId":"bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee","url":"private"}},"credentialIds":["chosen"]}),
        json!({"flowRead":"anything","credentialIds":["chosen"]}),
    ] {
        let response =
            support::send_console_json(&f.state, Method::POST, PROBE, body, Some(&grant), None)
                .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    let foreign = support::send_console_json(
        &f.state,
        Method::POST,
        &PROBE.replace("flow-pool", "other"),
        json!({"flowRead":"credits","credentialIds":["music"]}),
        Some(&grant),
        None,
    )
    .await;
    assert_eq!(foreign.status(), StatusCode::BAD_REQUEST);
    for (id, status) in [("chosen", "failed"), ("paused", "unsupported")] {
        let response = support::send_console_json(
            &f.state,
            Method::POST,
            PROBE,
            json!({"flowRead":"credits","credentialIds":[id]}),
            Some(&grant),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let data = support::parse_json(response).await;
        let result = &data["result"]["results"][0];
        assert_eq!(data["result"]["totalCount"], 1);
        assert_eq!(result["probePoint"], "flow_web_credits");
        assert_eq!(result["credentialId"], id);
        assert_eq!(result["status"], status);
        assert!(result.get("flowWeb").is_none() && result.get("assessment").is_none());
        assert!(!data.to_string().contains("http-session.json"));
    }
}

#[tokio::test]
async fn flow_web_videos_are_manual_no_store_and_obey_account_state() {
    let f = flow_fixture("not-a-flow-object");
    let grant = support::grant_console_secret_access(&f.state).await;
    let request = json!({"flowRead":{"videos":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"},"credentialIds":["paused"]});
    let response =
        support::send_console_json(&f.state, Method::POST, PROBE, request, Some(&grant), None)
            .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let data = support::parse_json(response).await;
    let result = &data["result"]["results"][0];
    assert_eq!(result["probePoint"], "flow_web_videos");
    assert_eq!(result["status"], "unsupported");
    assert!(result.get("flowWeb").is_none());
    assert!(!data.to_string().contains("aaaaaaaa-bbbb"));
}

#[tokio::test]
async fn flow_web_single_video_probe_is_private_and_never_borrows_a_session() {
    let f = flow_fixture("not-a-flow-object");
    let grant = support::grant_console_secret_access(&f.state).await;
    let video = json!({"projectId":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
                       "mediaId":"bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee"});
    let body = json!({"flowRead":{"video":video},"credentialIds":["chosen"]});
    let denied =
        support::send_console_json(&f.state, Method::POST, PROBE, body.clone(), None, None).await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let response =
        support::send_console_json(&f.state, Method::POST, PROBE, body, Some(&grant), None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let data = support::parse_json(response).await;
    let result = &data["result"]["results"][0];
    assert_eq!(result["probePoint"], "flow_web_video");
    assert_eq!(result["status"], "failed");
    assert!(result["message"]
        .as_str()
        .unwrap()
        .contains("flow_web_session_missing"));
    assert!(result.get("flowWeb").is_none());
    for private in ["not-a-flow-object", "aaaaaaaa-bbbb", "bbbbbbbb-bbbb"] {
        assert!(!data.to_string().contains(private));
    }
}

// Run alone with a dedicated object-root selection. No browser, cookie export,
// project titles or raw upstream response in the receipt.
#[tokio::test]
#[ignore = "requires explicit Flow read authorization and local object store"]
async fn flow_web_live_console_http_only() {
    assert!(std::env::var("FLOW_WEB_LIVE_READONLY").as_deref() == Ok("1"));
    let root = std::env::var_os("AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR").unwrap();
    assert!(std::path::Path::new(&root).is_absolute());
    assert!(std::env::var("AI_GATEWAY_OBJECT_STORAGE_DRIVER").as_deref() == Ok("local"));
    let key = std::env::var("FLOW_WEB_LIVE_OBJECT_KEY").unwrap();
    let mut f = flow_fixture(&key);
    // The shared loopback fixture allows only one second for upstream I/O.
    std::sync::Arc::get_mut(&mut f.state)
        .unwrap()
        .upstream_client = neuro_gateway::upstream::client::UpstreamClient::new(45);
    let grant = support::grant_console_secret_access(&f.state).await;
    let mut project = None;
    for op in ["credits", "projects", "models", "videos"] {
        let intent = if op == "videos" {
            let Some(id) = &project else { continue };
            json!({"videos":id})
        } else {
            json!(op)
        };
        let started = std::time::Instant::now();
        let response = support::send_console_json(
            &f.state,
            Method::POST,
            PROBE,
            json!({"flowRead":intent,"credentialIds":["chosen"]}),
            Some(&grant),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let data = support::parse_json(response).await;
        let result = &data["result"]["results"][0];
        let read = &result["flowWeb"];
        assert_eq!(result["credentialId"], "chosen");
        assert_eq!(result["providerId"], "flow-pool");
        assert!(result.get("assessment").is_none());
        let accepted = result["status"] == "passed" && read["kind"] == op;
        let families = read["families"].as_array();
        if let Some([one]) = read["projects"].as_array().map(Vec::as_slice) {
            project = one["id"].as_str().map(str::to_owned);
        }
        let video_variants = families
            .into_iter()
            .flatten()
            .filter(|f| f["kind"] == "video")
            .filter_map(|f| f["variants"].as_array())
            .flatten()
            .collect::<Vec<_>>();
        let specs = video_variants
            .iter()
            .filter(|v| v["videoSpec"].is_object())
            .count();
        let quoted = video_variants
            .iter()
            .filter(|v| v["videoSpec"].is_object() && v["credits"].is_u64())
            .count();
        let videos = read["videos"].as_array();
        let variants = families.map(|rows| {
            rows.iter()
                .filter_map(|row| row["variants"].as_array())
                .map(Vec::len)
                .sum::<usize>()
        });
        println!(
            "FLOW_READ {}",
            json!({"operation":op,"passed":accepted,
            "elapsedMs":started.elapsed().as_millis(),"message":result["message"],
            "available":read["available"],"resetAt":read["resetAt"],
            "familyCount":families.map(Vec::len),"variantCount":variants,
            "videoVariants":video_variants.len(),"videoSpecs":specs,"quotedSpecs":quoted,
            "videoCount":videos.map(Vec::len),
            "knownStatuses":videos.map(|rows| rows.iter().filter(|row| matches!(row["status"].as_str(), Some("running"|"completed"|"failed"))).count()),
            "projectCount":read["projects"].as_array().map(Vec::len),"truncated":read["truncated"]})
        );
        assert!(accepted, "read-only Flow console operation did not succeed");
        if op == "models" {
            assert!(variants.is_some_and(|count| (1..=512).contains(&count)));
            assert!(specs > 0 && quoted > 0);
        }
        if op == "videos" {
            assert!(read["projectId"].as_str() == project.as_deref());
            assert!(videos.is_some_and(|rows| rows.len() <= 50));
        }
    }
}

#[test]
fn flow_web_has_an_independent_http_only_preset_without_claimed_models() {
    let preset = get_builtin_preset("flow-web").expect("Google Flow must have its own preset");
    assert_eq!(preset.adapter, "flow_web_compatible");
    assert_eq!(
        preset.execution_mode,
        Some(ProviderExecutionMode::DirectHttp)
    );
    assert!(preset.default_model.is_none());
    let payload: ProviderAccountPayload = serde_json::from_value(json!({
        "adapter":"flow_web_compatible", "base_url":"https://flow.google.com", "api_key":"",
        "execution_mode":"browser_backed", "endpoint_execution_modes":{"images_generations":"browser_backed"}
    })).unwrap();
    for endpoint in [
        EndpointKind::ImagesGenerations,
        EndpointKind::VideosGenerations,
    ] {
        assert_eq!(
            payload.resolve_execution_mode(endpoint),
            ProviderExecutionMode::DirectHttp
        );
    }
}

#[tokio::test]
async fn flow_web_public_media_ingress_never_submits_without_fresh_http_proof() {
    let document = serde_json::from_value(json!({"providers":[{
        "id":"flow-web","preset":"flow-web","base_url":"https://flow.google.com",
        "explicit_credentials_only":true,"supported_models":["unverified-flow-model"],
        "call_flow":{"special_adapter":"flow_web","fingerprint_adapter":"session"},
        "credentials":[{"id":"fixture","runtime_state_object_key":"credential-runtime/flow-web/fixture/http-cookies.json"}]
    }],"model_routes":[{"pattern":"unverified-flow-model","provider_ids":["flow-web"]}],"aliases":{}})).unwrap();
    let fixture = support::ConsoleStateFixture::new(document, true);
    for path in ["/v1/images/generations", "/v1/videos/generations"] {
        let response = neuro_gateway::http::router::build_router(fixture.state.clone()).oneshot(
            Request::post(path).header("authorization", "Bearer public-api-contract-secret")
                .header("content-type", "application/json").body(Body::from(json!({
                    "model":"unverified-flow-model","prompt":"Synthetic only; must not reach Google"
                }).to_string())).unwrap()
        ).await.unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = support::parse_json(response).await;
        assert_eq!(
            body["error"]["code"], "flow_web_fresh_proof_unavailable",
            "{body}"
        );
        assert!(body.get("data").is_none());
    }
}
