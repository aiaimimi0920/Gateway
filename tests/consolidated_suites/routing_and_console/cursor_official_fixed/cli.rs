//! Manual Windows smoke only. No caller-selected file, argument, prompt or environment.
use super::QUESTION;
mod command;
mod workspace;
use command::{error_marker, Call};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

// Reuse the worker's Job Object for cleanup, not as a filesystem sandbox.
#[path = "../../../../src/upstream/producer_browser_worker_tree.rs"]
mod tree;
const VERSION: &str = "2026.08.11-e8db854";
const LIMIT: usize = 64 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Profile {
    dir: PathBuf,
    work: PathBuf,
    install: PathBuf,
    confirmed: Option<workspace::Confirmed>,
    pub(super) question_started: AtomicBool,
}

impl Profile {
    pub(super) fn new(root: &Path) -> Result<Self> {
        let local =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("missing Windows profile")?);
        let install = local.join("cursor-agent").join("versions").join(VERSION);
        for (name, hash) in [
            (
                "node.exe",
                "56dbd529d1eaa0f59c8f015ea604fe3d505a77ef9592fc4aed8030dc79f1bc14",
            ),
            (
                "index.js",
                "fca169d7955d80a6e725f2beee2ffbbfe9642b288dcf0a877d6cb7a87d208706",
            ),
        ] {
            let path = install.join(name);
            if !path
                .canonicalize()
                .map_err(|_| "official CLI not installed")?
                .to_string_lossy()
                .to_ascii_lowercase()
                .starts_with(r"\\?\c:\")
            {
                return Err("local Windows install required");
            }
            let mut hash_state = Sha256::new();
            let mut file = std::fs::File::open(path).map_err(|_| "official CLI unreadable")?;
            std::io::copy(&mut file, &mut hash_state).map_err(|_| "CLI identity read failed")?;
            if hex::encode(hash_state.finalize()) != hash {
                return Err("CLI version or build mismatch");
            }
        }
        let dir = root.join("probe-profile");
        let work = dir.join("empty");
        std::fs::create_dir(&dir).map_err(|_| "fresh profile required")?;
        for name in [
            "empty",
            "home",
            "home/.cursor",
            "tmp",
            "no-programs",
            "offline-home",
            "offline-config",
            "offline-local",
            "offline-roaming",
        ] {
            std::fs::create_dir(dir.join(name)).map_err(|_| "fresh profile setup failed")?;
        }
        workspace::check_ancestors(&work)?;
        let denied = json!({"version":1,"editor":{"vimMode":false},"maxMode":false,
            "approvalMode":"allowlist","permissions":{"allow":[],"deny":[
                "Shell(*)","Read(**)","Write(**)","WebFetch(*)","Mcp(*:*)"]},
            "sandbox":{"mode":"enabled","readBoundary":"workspace"}});
        std::fs::write(dir.join("home/.cursor/cli-config.json"), denied.to_string())
            .map_err(|_| "could not create isolated permissions")?;
        std::fs::write(
            dir.join("offline-config/cli-config.json"),
            denied.to_string(),
        )
        .map_err(|_| "could not create offline permissions")?;
        Ok(Self {
            dir,
            work,
            install,
            confirmed: None,
            question_started: AtomicBool::new(false),
        })
    }

    pub(super) fn with_confirmed_workspace(mut self, id: &str) -> Result<Self> {
        self.confirmed = Some(workspace::Confirmed::open(id)?);
        Ok(self)
    }

    pub(super) async fn check_local_sandbox(&self) -> Result<()> {
        self.invoke(Call::SandboxCheck).await.map(|_| ())
    }

    pub(super) async fn check_live_host(&self) -> Result<()> {
        // CLI enablement and actual workspace isolation are separate requirements.
        // Do not fall back to interactive allowlist mode for a headless request.
        self.invoke(Call::SandboxEnable).await?;
        self.check_local_sandbox().await
    }

    async fn invoke(&self, call: Call) -> Result<Vec<u8>> {
        let offline = matches!(call, Call::SandboxEnable | Call::SandboxCheck);
        let confirmed = self.confirmed.as_ref().filter(|_| !offline);
        if let Some(workspace) = confirmed {
            workspace.validate()?;
        }
        let home = confirmed
            .map(|w| w.home())
            .unwrap_or_else(|| self.dir.join(if offline { "offline-home" } else { "home" }));
        let seconds = if call == Call::Question { 140 } else { 20 };
        let mut cmd = Command::new(self.install.join("node.exe"));
        cmd.env_clear()
            .current_dir(
                confirmed
                    .map(|w| w.work())
                    .unwrap_or_else(|| self.work.clone()),
            )
            .kill_on_drop(true)
            .creation_flags(0x0800_0000)
            .arg(self.install.join("index.js"))
            .args(call.args())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Only the official client accesses its standard Windows AppData identity.
        // Never import the shell environment, proxy, API keys or caller-supplied flags.
        for name in ["SystemRoot", "WINDIR"] {
            let value = std::env::var_os(name).ok_or("missing Windows environment")?;
            cmd.env(name, value);
        }
        // The pinned CLI's sandbox launcher calls split on PATH. Supply a private,
        // empty directory, never the user's PATH, system tools or the working directory.
        cmd.env("PATH", self.dir.join("no-programs"));
        for (key, local) in [
            ("APPDATA", "offline-roaming"),
            ("LOCALAPPDATA", "offline-local"),
        ] {
            if offline {
                cmd.env(key, self.dir.join(local));
            } else {
                cmd.env(
                    key,
                    std::env::var_os(key).ok_or("missing Windows environment")?,
                );
            }
        }
        for name in ["HOME", "USERPROFILE"] {
            cmd.env(name, &home);
        }
        for name in ["TEMP", "TMP"] {
            cmd.env(name, self.dir.join("tmp"));
        }
        cmd.env(
            "CURSOR_CONFIG_DIR",
            if offline {
                self.dir.join("offline-config")
            } else {
                home.join(".cursor")
            },
        )
        .env("NO_OPEN_BROWSER", "1");
        if offline {
            // No account, prompt or model in this subcommand. Do not give it a live API or proxy.
            for key in [
                "CURSOR_API_ENDPOINT",
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
            ] {
                cmd.env(key, "http://127.0.0.1:0");
            }
        }
        let mut tree = tree::ProcessTreeGuard::prepare(&mut cmd).map_err(|_| "job setup failed")?;
        if call == Call::Question {
            confirmed
                .ok_or("manually confirmed workspace required")?
                .claim()?;
        }
        let mut child = cmd.spawn().map_err(|_| "official CLI spawn failed")?;
        if call == Call::Question {
            self.question_started.store(true, Ordering::SeqCst);
        }
        if tree.attach(&child).is_err() {
            let _ = child.kill().await;
            return Err("could not assign official CLI to job");
        }
        let out = child.stdout.take().ok_or("missing stdout")?;
        let err = child.stderr.take().ok_or("missing stderr")?;
        let result = tokio::time::timeout(Duration::from_secs(seconds), async {
            tokio::try_join!(child.wait(), bounded(out), bounded(err))
        })
        .await;
        tree.terminate();
        let _ = child.wait().await;
        let (status, out, err) = result
            .map_err(|_| "official CLI timed out; no retry")?
            .map_err(|_| "official CLI output limit or IO error")?;
        if !status.success() {
            // In stream-json mode errors can also be reported on stdout. Neither
            // stream is safe to log verbatim, even for this fixed synthetic input.
            let markers = [error_marker(&err), error_marker(&out)];
            eprintln!(
                "Official CLI exit={:?} stderr_marker={} stdout_marker={}",
                status.code(),
                markers[0],
                markers[1]
            );
            if offline && markers.contains(&"windows_sandbox_no_filesystem") {
                return Err("windows_sandbox_no_filesystem");
            }
            if offline && markers.contains(&"sandbox_platform_unsupported") {
                return Err("sandbox_platform_unsupported");
            }
            return Err("official CLI exited with an error; no retry");
        }
        Ok(out)
    }

    pub(super) async fn preflight(&self) -> Result<()> {
        let status: Value = serde_json::from_slice(&self.invoke(Call::Status).await?)
            .map_err(|_| "unrecognized CLI status")?;
        if status["status"] != "authenticated" || status["isAuthenticated"] != true {
            return Err("CLI is not authenticated");
        }
        let about: Value = serde_json::from_slice(&self.invoke(Call::About).await?)
            .map_err(|_| "unrecognized CLI account summary")?;
        if about["cliVersion"] != VERSION || about["subscriptionTier"] != "Free" {
            return Err("exact official CLI version and Free plan required");
        }
        let email = status["userInfo"]["email"]
            .as_str()
            .filter(|e| !e.is_empty())
            .ok_or("account identity not reported")?;
        if !about["userEmail"]
            .as_str()
            .is_some_and(|e| email.eq_ignore_ascii_case(e))
        {
            return Err("status and account identities do not match");
        }
        Ok(())
    }

    pub(super) async fn fixed_question(&self) -> Result<String> {
        let out = self.invoke(Call::Question).await?;
        let answer = verified_answer(&out);
        if answer.is_err() {
            // A matching terminal frame alone is not acceptance. Report only booleans.
            let mut terminal = false;
            let mut expected_text = false;
            let mut tool_event = false;
            for line in out.split(|b| *b == b'\n') {
                if let Ok(frame) = serde_json::from_slice::<Value>(line) {
                    terminal |= frame["type"] == "result";
                    expected_text |= frame["type"] == "result" && frame["result"] == "323";
                    tool_event |= frame["type"] == "tool_call";
                }
            }
            eprintln!("Official CLI receipt rejected: terminal={terminal} expected_text={expected_text} tool_event={tool_event}");
        }
        answer
    }
}

async fn bounded(mut stream: impl AsyncRead + Unpin) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(out);
        }
        if out.len() + n > LIMIT {
            return Err(std::io::Error::other("CLI output limit"));
        }
        out.extend_from_slice(&chunk[..n]);
    }
}

pub(super) fn verified_answer(out: &[u8]) -> Result<String> {
    let mut session = None;
    let mut answer = None;
    for line in std::str::from_utf8(out)
        .map_err(|_| "invalid output encoding")?
        .lines()
    {
        let e: Value = serde_json::from_str(line).map_err(|_| "invalid output frame")?;
        let sid = e["session_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("missing session")?;
        if answer.is_some() || session.as_deref().is_some_and(|s| s != sid) {
            return Err("unexpected event sequence");
        }
        match e["type"].as_str() {
            Some("system")
                if session.is_none()
                    && e["subtype"] == "init"
                    && e["model"]
                        .as_str()
                        .is_some_and(|m| m.eq_ignore_ascii_case("auto")) =>
            {
                session = Some(sid.to_owned())
            }
            Some(role @ ("user" | "assistant"))
                if session.is_some()
                    && e["message"]["role"] == role
                    && e["message"]["content"].as_array().is_some_and(|ps| {
                        !ps.is_empty()
                            && ps.iter().all(|p| {
                                p["type"] == "text"
                                    && p["text"].is_string()
                                    && (role != "user" || p["text"] == QUESTION)
                            })
                    }) => {}
            Some("result")
                if session.is_some()
                    && e["subtype"] == "success"
                    && e["is_error"] == false
                    && e["result"] == "323" =>
            {
                answer = e["result"].as_str().map(str::to_owned)
            }
            _ => return Err("unexpected Cursor event, model, tool or answer"),
        }
    }
    answer.ok_or("missing terminal success")
}
