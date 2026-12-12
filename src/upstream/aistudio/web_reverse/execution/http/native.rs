//! The same Gateway binary runs SpiderMonkey in a disposable, isolated process.
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::Fail;

const INPUT_LIMIT: usize = 12 * 1024 * 1024;
const OUTPUT_LIMIT: u64 = 128 * 1024;
const PROOF_LIMIT: usize = 64 * 1024;
const PROOF_TIMEOUT: Duration = Duration::from_secs(65);

/// Fail before any authenticated network request when this build has no proof runtime.
pub(super) fn ensure_available() -> Result<(), Fail> {
    #[cfg(feature = "aistudio-waa")]
    if gateway_aistudio_waa::runtime_linked() {
        return Ok(());
    }
    Err(Fail("aistudio_http_waa_helper_missing"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HostReply {
    ok: bool,
    proof: Option<String>,
    timed_out: Option<bool>,
}

/// Exit status and reply of the isolated host, projected without forwarding any text.
fn decode(status: Option<i32>, timed_out: bool, stdout: &[u8]) -> Result<String, Fail> {
    let reply: Option<HostReply> = serde_json::from_slice(stdout).ok();
    if status == Some(2) {
        return Err(Fail("aistudio_http_worker_failed"));
    }
    let deadline = reply.as_ref().is_some_and(|r| r.timed_out == Some(true));
    if timed_out || status == Some(1) && reply.as_ref().is_some_and(|r| !r.ok) && deadline {
        return Err(Fail("aistudio_http_deadline_exceeded"));
    }
    match reply {
        Some(HostReply {
            ok: true,
            proof: Some(proof),
            timed_out: None,
        }) if status == Some(0) && proof.starts_with('!') && proof.len() <= PROOF_LIMIT => {
            Ok(proof)
        }
        _ => Err(Fail("aistudio_http_waa_failed")),
    }
}

pub(super) async fn proof(input: &Value) -> Result<String, Fail> {
    let encoded = serde_json::to_vec(input).map_err(|_| Fail("aistudio_http_input_invalid"))?;
    if encoded.len() > INPUT_LIMIT {
        return Err(Fail("aistudio_http_waa_input_limit"));
    }
    let spawn_failed = || Fail("aistudio_http_worker_failed");
    let exe = std::env::current_exe().map_err(|_| spawn_failed())?;
    let mut command = tokio::process::Command::new(exe);
    // The child receives no Gateway configuration, secrets or proxy environment.
    command
        .arg("--aistudio-runtime")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = command.spawn().map_err(|_| spawn_failed())?;
    let (mut stdin, stdout) = (
        child.stdin.take().ok_or_else(spawn_failed)?,
        child.stdout.take().ok_or_else(spawn_failed)?,
    );
    let run = async {
        let writer = async move {
            let _ = stdin.write_all(&encoded).await;
            drop(stdin); // EOF tells the host the envelope is complete.
        };
        let reader = async {
            let mut out = Vec::new();
            stdout
                .take(OUTPUT_LIMIT)
                .read_to_end(&mut out)
                .await
                .map(|_| out)
                .unwrap_or_default()
        };
        let ((), out) = tokio::join!(writer, reader);
        (child.wait().await.ok().and_then(|s| s.code()), out)
    };
    match tokio::time::timeout(PROOF_TIMEOUT, run).await {
        Ok((status, out)) => decode(status, false, &out),
        // Dropping the future drops the child handle, and kill_on_drop terminates it.
        Err(_) => decode(None, true, b""),
    }
}

#[cfg(test)]
pub(super) fn decode_for_test(
    status: Option<i32>,
    timed_out: bool,
    stdout: &[u8],
) -> Result<String, Fail> {
    decode(status, timed_out, stdout)
}
