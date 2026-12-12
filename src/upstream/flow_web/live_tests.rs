//! Opt-in checks. Only the separate single-video test can submit a generation.
use super::*;
use crate::upstream::{
    execute_producer_browser_worker_process, PreparedProducerBrowserWorkerLaunch,
};
use serde_json::json;
use std::path::PathBuf;

#[tokio::test]
#[ignore = "one paid video submission, explicit account, consent and run UUID required"]
async fn flow_web_live_video_http_once() {
    let account = local_account();
    let bytes = material(&account).await.unwrap();
    let result = video_once::run(&bytes).await;
    if let Err(error) = &result {
        println!("FLOW_VIDEO {}", json!({"errorCode":error.code}));
    }
    assert!(
        result.is_ok(),
        "Video not confirmed; do not retry automatically"
    );
}

fn local_account() -> ProviderAccountPayload {
    assert_eq!(
        std::env::var("AI_GATEWAY_OBJECT_STORAGE_DRIVER").as_deref(),
        Ok("local")
    );
    assert!(
        PathBuf::from(std::env::var_os("AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR").unwrap())
            .is_absolute()
    );
    let key = std::env::var("FLOW_WEB_LIVE_OBJECT_KEY").unwrap();
    serde_json::from_value(json!({
        "base_url":"https://flow.google.com","adapter":"flow_web_compatible","api_key":"",
        "runtime_state_object_key":key
    }))
    .unwrap()
}

// Unlike the interactive test below, this needs only an existing local Flow
// credential. It cannot POST a generation even if the account has credits.
#[tokio::test]
#[ignore = "explicit FLOW_WEB_LIVE_READONLY=1 and an existing local account"]
async fn flow_web_live_video_dry_run() {
    assert_eq!(std::env::var("FLOW_WEB_LIVE_READONLY").as_deref(), Ok("1"));
    let account = local_account();
    let client = crate::http_client::builder()
        .redirect(rquest::redirect::Policy::none())
        .retry(rquest::retry::Policy::never())
        .timeout(Duration::from_secs(45))
        .build()
        .unwrap();
    let projects = inspect(&client, &account, FlowRead::Projects)
        .await
        .unwrap();
    let projects = serde_json::to_value(projects).unwrap();
    let [one] = projects["projects"].as_array().unwrap().as_slice() else {
        panic!("one existing project required")
    };
    assert!(projects["truncated"] == false);
    let id = snapshot::uuid(one["id"].as_str().unwrap()).unwrap();
    let catalog = inspect(&client, &account, FlowRead::Models).await.unwrap();
    let summary = video_probe::report(&serde_json::to_value(catalog).unwrap(), id);
    println!("FLOW_VIDEO_DRY_RUN {summary}");
    assert!(summary["cases"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["draftItems"] == 1));
}

#[tokio::test]
#[ignore = "requires explicit FLOW_WEB_LIVE_READONLY=1 and manual Google login"]
async fn flow_web_live_readonly_authentication() {
    assert_eq!(std::env::var("FLOW_WEB_LIVE_READONLY").as_deref(), Ok("1"));
    let root = PathBuf::from(
        std::env::var_os("FLOW_WEB_LIVE_TEMP_ROOT").expect("explicit temporary root required"),
    );
    assert!(root.is_absolute());
    let output = execute_producer_browser_worker_process(
        PreparedProducerBrowserWorkerLaunch {
            node_bin: "node".into(),
            script_path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("scripts/flow-auth-worker.mjs"),
            stdin_json: serde_json::to_vec(&json!({"tempRoot":root})).unwrap(),
        },
        Duration::from_secs(25 * 60),
    )
    .await;
    let mut receipt = json!({"provider":"flow-web","loginMaterialExported":false,
        "generationSubmitted":false,"generationAccepted":false,"runtimeTransport":"direct_http"});
    let result = match output {
        Ok(output) => {
            let client = crate::http_client::builder()
                .redirect(rquest::redirect::Policy::none())
                .build()
                .unwrap();
            read_credits_bundle(&client, &output.stdout)
                .await
                .map(|_| ())
        }
        Err(_) => Err(failure(
            "flow_web_capture_failed",
            "Flow interactive capture failed; private details omitted.",
        )),
    };
    receipt["readOnlyAuthenticationPassed"] = json!(result.is_ok());
    if let Err(error) = &result {
        receipt["errorCode"] = json!(error.code);
    }
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("readonly.safe.json"),
        serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();
    assert!(
        result.is_ok(),
        "Flow readonly check failed: {}",
        result.err().and_then(|e| e.code).unwrap_or_default()
    );
}
