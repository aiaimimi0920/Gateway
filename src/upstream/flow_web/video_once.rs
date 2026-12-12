//! Opt-in live test only. One quoted clip on the sole existing project.
//! Never retry submission, even when delivery or the job outcome is unknown.
use super::{failure, session::FlowCookies, snapshot, transport, video_probe, wire, FlowRead};
use crate::error::GatewayError;
use serde_json::{json, Value};
use std::{env, fs, path::Path, time::Duration};
use uuid::Uuid;

pub(super) async fn run(bytes: &[u8]) -> Result<(), GatewayError> {
    let nonce = env::var("FLOW_WEB_VIDEO_RUN_ID")
        .ok()
        .and_then(|s| snapshot::uuid(&s).filter(|id| id.to_string() == s))
        .filter(|_| {
            env::var("FLOW_WEB_VIDEO_ACTION").as_deref() == Ok("submit-one")
                && env::var_os("FLOW_WEB_LIVE_READONLY").is_none()
                && env::var_os("FLOW_WEB_IMAGE_ACTION").is_none()
                && env::var("AI_GATEWAY_OBJECT_STORAGE_DRIVER").as_deref() == Ok("local")
        })
        .ok_or_else(|| failure("flow_web_probe_disabled", "缺少本次单条视频测试授权。"))?;
    let mut cookies = FlowCookies::from_bundle(bytes)?;
    let client = crate::http_client::builder()
        .redirect(rquest::redirect::Policy::none())
        .retry(rquest::retry::Policy::never())
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| failure("flow_web_client_failed", "无法创建 Flow HTTP 客户端。"))?;
    tokio::time::timeout(
        Duration::from_secs(200),
        attempt(&client, &mut cookies, nonce),
    )
    .await
    .map_err(|_| failure("flow_web_deadline_exceeded", "视频测试超时，禁止自动重发。"))?
}

async fn inspect(
    client: &rquest::Client,
    cookies: &mut FlowCookies,
    op: FlowRead,
) -> Result<Value, GatewayError> {
    let text = transport::read(client, cookies, op).await?;
    Ok(serde_json::to_value(snapshot::decode(op, &text)?).unwrap())
}

async fn attempt(
    client: &rquest::Client,
    cookies: &mut FlowCookies,
    nonce: Uuid,
) -> Result<(), GatewayError> {
    let projects = inspect(client, cookies, FlowRead::Projects).await?;
    let project = projects["projects"]
        .as_array()
        .filter(|rows| rows.len() == 1 && projects["truncated"] == false)
        .and_then(|rows| rows[0]["id"].as_str())
        .and_then(snapshot::uuid)
        .ok_or_else(|| failure("flow_web_project_ambiguous", "要求唯一的现有项目。"))?;
    let listing = inspect(client, cookies, FlowRead::Videos(project)).await?;
    let catalog = inspect(client, cookies, FlowRead::Models).await?;
    let (price, draft) = video_probe::single(&catalog, project).ok_or_else(|| {
        failure(
            "flow_web_quote_unavailable",
            "没有符合本次测试预算的精确报价。",
        )
    })?;
    println!(
        "FLOW_VIDEO {}",
        json!({"model":video_probe::SINGLE_MODEL, "quote":price, "availableBefore":catalog["available"],
            "videosBefore":listing["videos"].as_array().map(Vec::len),
            "aspect":"9:16","resolution":"720p","seconds":3})
    );
    let boot = transport::open(client, cookies).await?;
    let at = boot
        .at
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failure("flow_web_bootstrap_invalid", "缺少 Flow 会话表单参数。"))?;
    let rpc = video_probe::RPC;
    let form = wire::encode_form(
        &[json!([rpc, draft.to_string(), null, "generic"])],
        Some(at),
    );
    let request =
        transport::rpc_request(client, cookies, &boot, rpc, &format!("/project/{project}"))?
            .body(form);

    // Reserve the authorization before the only side effect, across test invocations.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/provider-evidence");
    fs::create_dir_all(&dir)
        .and_then(|_| fs::File::create_new(dir.join(format!("flow-web-video-{nonce}.attempt"))))
        .map_err(|_| failure("flow_web_attempt_blocked", "已尝试提交或无法记录本次授权。"))?;
    println!("FLOW_VIDEO {}", json!({"attempt":1,"count":1,"rpc":rpc}));
    let response = request.send().await.map_err(|_| {
        failure(
            "flow_web_delivery_unknown",
            "视频请求交付状态未知，禁止自动重发。",
        )
    })?;
    println!("FLOW_VIDEO {}", json!({"http":response.status().as_u16()}));
    let (text, headers) = transport::body(response, wire::byte_limit(rpc)).await?;
    let receipt = video_probe::Receipt::decode(project, &text);
    println!(
        "FLOW_VIDEO {}",
        json!({"receiptConfirmed":receipt.is_ok(),
        "rpcResult":video_probe::rpc_summary(&text)})
    );
    cookies.receive(transport::RPC, &headers)?;

    // A balance observation is not settlement. Preserve a denial if reading it fails.
    let balance = inspect(client, cookies, FlowRead::Credits).await;
    println!(
        "FLOW_VIDEO {}",
        json!({
            "availableAfter":balance.as_ref().ok().map(|v| &v["available"]),
            "balanceError":balance.as_ref().err().and_then(|e| e.code.as_deref())
        })
    );
    let receipt = receipt?;
    for delay in [0, 5, 10, 15, 20, 25, 30] {
        tokio::time::sleep(Duration::from_secs(delay)).await;
        let listing = inspect(client, cookies, FlowRead::Videos(project)).await?;
        let status = receipt.status(&listing);
        println!("FLOW_VIDEO {}", json!({"matchedStatus":status}));
        match status {
            Some("completed") => return Ok(()),
            Some("failed") => return Err(failure("flow_web_video_failed", "本次视频任务失败。")),
            _ => {}
        }
    }
    Err(failure(
        "flow_web_video_pending",
        "未确认视频任务终态，禁止自动重发。",
    ))
}
