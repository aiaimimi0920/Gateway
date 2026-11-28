//! Account eligibility evidence only. Files, commands and environment do not come from HTTP.
use sha2::{Digest, Sha256};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};

#[path = "../../../../src/upstream/producer_browser_worker_tree.rs"]
mod tree;

pub(super) async fn check(authorize: bool) -> bool {
    let python = Path::new("C:/Users/vmjcv/scoop/apps/python312/3.12.10/python.exe");
    let Ok(bytes) = std::fs::read(python) else {
        return false;
    };
    if hex::encode(Sha256::digest(bytes))
        != "4d6f5f81a4bca11191c4c7c6b43632694d0a4ce74e068619d8fdc161d469859a"
    {
        return false;
    }
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools");
    let mut cmd = Command::new(python);
    cmd.env_clear()
        .env("SystemRoot", r"C:\Windows")
        .env("WINDIR", r"C:\Windows")
        .current_dir(&tools)
        .kill_on_drop(true)
        .creation_flags(0x0800_0000)
        .args(["-IB", "probe-cursor-sdk-account.py"])
        .arg(if authorize { "authorize" } else { "check" })
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut tree) = tree::ProcessTreeGuard::prepare(&mut cmd) else {
        return false;
    };
    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    if tree.attach(&child).is_err() {
        let _ = child.kill().await;
        return false;
    }
    let mut out = Vec::new();
    let mut reader = child.stdout.take().unwrap().take(2049);
    let result = tokio::time::timeout(
        Duration::from_secs(if authorize { 755 } else { 45 }),
        async { tokio::try_join!(child.wait(), reader.read_to_end(&mut out)) },
    )
    .await;
    if !matches!(result, Ok(Ok(_))) || out.len() > 2048 {
        return false;
    }
    // A failed login/catalog is still a valid *negative* operator observation, not success.
    // Never echo the child output wholesale. The launcher saves only the same fixed markers.
    let markers: Vec<_> = String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|s| {
            let v: serde_json::Value = serde_json::from_str(s).ok()?;
            v.get("event")?.as_str().map(str::to_owned)
        })
        .collect();
    let Some(last) = markers.last() else {
        return false;
    };
    let observed = if authorize {
        let failures = ["login", "identity", "catalog"].iter().any(|p| {
            ["400", "401", "402", "403", "404", "429", "unknown"]
                .iter()
                .any(|s| last == &format!("{p}_failed_{s}"))
        });
        failures
            || matches!(
                last.as_str(),
                "auto_not_listed"
                    | "auto_listed_billing_unverified"
                    | "credential_scope_unverified"
                    | "identity_mismatch"
                    | "catalog_invalid"
                    | "local_timeout"
            )
    } else {
        last == "isolated_sdk_loaded" && matches!(result, Ok(Ok((s, _))) if s.success())
    };
    if observed {
        eprintln!("SDK metadata-only receipt: {last}, sdk_model_sends=0");
    }
    observed
}
