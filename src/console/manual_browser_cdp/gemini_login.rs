//! Positive, read-only login evidence from the owned post-login Gemini tab.
use super::{send_cdp_command, send_cdp_payload, CdpStream};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, PartialEq)]
enum PageCheck {
    Ready,
    Pending(&'static str),
}

fn page_check(reply: &Value) -> PageCheck {
    // The target may navigate or throw during evaluation. Never echo its error, text
    // or an unexpected result into a receipt. Only the exact positive signal admits.
    if reply.get("exceptionDetails").is_some() || reply["result"]["type"] != "string" {
        return PageCheck::Pending("gemini_login_check_failed");
    }
    let reason = match reply["result"]["value"].as_str() {
        Some("ready") => return PageCheck::Ready,
        Some("account_missing") => "gemini_account_control_missing",
        Some("composer_missing") => "gemini_composer_missing",
        Some("sign_in") => "gemini_sign_in_visible",
        Some("wrong_account") => "gemini_non_default_account",
        Some("challenge") => "gemini_verification_visible",
        Some("loading") => "gemini_app_not_ready",
        Some("outside_app") => "gemini_app_page_missing",
        _ => "gemini_login_check_failed",
    };
    PageCheck::Pending(reason)
}

fn check_target(raw: &str) -> Result<(), &'static str> {
    let url = url::Url::parse(raw).map_err(|_| "gemini_app_page_missing")?;
    match url.origin().ascii_serialization().as_str() {
        "https://accounts.google.com" => return Err("gemini_sign_in_visible"),
        "https://gemini.google.com" if url.scheme() == "https" => {}
        _ => return Err("gemini_app_page_missing"),
    }
    let mut users = url.query_pairs().filter(|(key, _)| key == "authuser");
    if users.next().is_some_and(|(_, user)| user != "0")
        || users.next().is_some()
        || (url.path().starts_with("/u/") && !url.path().starts_with("/u/0/"))
    {
        return Err("gemini_non_default_account");
    }
    let app = url.path() == "/app"
        || url.path().starts_with("/app/")
        || url.path() == "/u/0/app"
        || url.path().starts_with("/u/0/app/");
    app.then_some(()).ok_or("gemini_app_page_missing")
}

pub(super) async fn verify(ws: &mut CdpStream, next_id: &mut u64) -> Result<(), &'static str> {
    // Navigation may replace a target or its execution context. Re-enumerate only owned
    // default-account app pages under one deadline, never treat a challenge as signed in.
    let mut reason = "gemini_app_page_missing";
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let targets = send_cdp_command(
                ws,
                *next_id,
                "Target.getTargets",
                json!({}),
                Duration::from_secs(3),
            )
            .await?;
            *next_id += 1;
            if let Some(items) = targets.get("targetInfos").and_then(Value::as_array) {
                let mut pending = None;
                let mut no_app = "gemini_app_page_missing";
                for item in items {
                    if item.get("type").and_then(Value::as_str) != Some("page") {
                        continue;
                    }
                    let Some(raw) = item.get("url").and_then(Value::as_str) else {
                        continue;
                    };
                    if let Err(code) = check_target(raw) {
                        if code != "gemini_app_page_missing" {
                            no_app = code;
                        }
                        continue;
                    }
                    let Some(target) = item.get("targetId").and_then(Value::as_str) else {
                        continue;
                    };
                    match probe(ws, next_id, target).await {
                        Ok(PageCheck::Ready) => return Ok(()),
                        Ok(PageCheck::Pending(code)) => pending = Some(code),
                        // A destroyed target/context is transient only within this bounded loop.
                        Err("cdp_command_error") => pending = Some("gemini_login_check_failed"),
                        Err(code) => return Err(code),
                    }
                }
                reason = pending.unwrap_or(no_app);
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
    .map_err(|_| reason)?
}

async fn probe(
    ws: &mut CdpStream,
    next_id: &mut u64,
    target: &str,
) -> Result<PageCheck, &'static str> {
    let attached = send_cdp_command(
        ws,
        *next_id,
        "Target.attachToTarget",
        json!({"targetId":target,"flatten":true}),
        Duration::from_secs(3),
    )
    .await;
    *next_id += 1;
    let attached = attached?;
    let session = attached
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or("gemini_page_attach_failed")?;
    let result = send_cdp_payload(
        ws,
        *next_id,
        json!({
            "id":*next_id, "sessionId":session, "method":"Runtime.evaluate",
            "params":{"expression":include_str!("gemini_login_check.js"),"returnByValue":true}
        }),
        Duration::from_secs(3),
    )
    .await;
    *next_id += 1;
    let _ = send_cdp_command(
        ws,
        *next_id,
        "Target.detachFromTarget",
        json!({"sessionId":session}),
        Duration::from_secs(2),
    )
    .await;
    *next_id += 1;
    result.map(|value| page_check(&value))
}

#[cfg(test)]
#[path = "gemini_login_tests.rs"]
mod tests;
