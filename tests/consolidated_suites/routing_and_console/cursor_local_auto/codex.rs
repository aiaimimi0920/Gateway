//! Opt-in actual *client*, never cursor-agent. No user config, credentials or external model.
use std::{path::Path, process::Stdio, time::Duration};
use tokio::process::Command;

pub(super) async fn check(gateway: &str, key: &str, root: &Path, model: &'static str) {
    assert!(matches!(model, super::AUTO | super::FIXTURE));
    let base = reqwest::Url::parse(gateway).unwrap();
    assert_eq!(
        (base.scheme(), base.host_str()),
        ("http", Some("127.0.0.1"))
    );
    assert_ne!(base.port().unwrap(), 4200);
    let exe = std::fs::canonicalize(
        std::env::var_os("GATEWAY_TEST_CODEX_EXE").expect("explicit local Codex CLI required"),
    )
    .unwrap();
    let scope = if model == super::AUTO {
        "candidate"
    } else {
        "control"
    };
    let work = root.join(format!("{scope}-empty"));
    let home = root.join(format!("{scope}-synthetic-home"));
    std::fs::create_dir(&work).unwrap();
    std::fs::create_dir(&home).unwrap();
    let mut cmd = Command::new(exe);
    cmd.env_clear()
        .current_dir(&work)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for k in ["SystemRoot", "WINDIR"] {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    for k in [
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "CODEX_HOME",
        "TEMP",
        "TMP",
    ] {
        cmd.env(k, &home);
    }
    for k in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"] {
        cmd.env(k, "http://127.0.0.1:1");
    }
    cmd.env("NO_PROXY", "127.0.0.1,localhost")
        .env("OTEL_SDK_DISABLED", "true")
        .env("OFFLINE_GATEWAY_KEY", key)
        .args([
            "exec",
            "--ignore-user-config",
            "--ignore-rules",
            "--ephemeral",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--color",
            "never",
            "--json",
            "-m",
            model,
        ]);
    for setting in [
        "model_provider=\"fixture\"",
        "approval_policy=\"never\"",
        "project_doc_max_bytes=0",
        "check_for_update_on_startup=false",
        "web_search=\"disabled\"",
        "analytics.enabled=false",
        "feedback.enabled=false",
        "features.apps=false",
        "features.plugins=false",
        "features.remote_models=false",
        "model_providers.fixture.name=\"Loopback only\"",
        "model_providers.fixture.wire_api=\"responses\"",
        "model_providers.fixture.requires_openai_auth=false",
        "model_providers.fixture.env_key=\"OFFLINE_GATEWAY_KEY\"",
        "model_providers.fixture.supports_websockets=false",
        "model_providers.fixture.request_max_retries=0",
        "model_providers.fixture.stream_max_retries=0",
    ] {
        cmd.args(["-c", setting]);
    }
    cmd.arg("-c")
        .arg(format!("model_providers.fixture.base_url=\"{gateway}/v1\""))
        .arg(super::receipt::QUESTION);
    let mut proc = cmd.spawn().unwrap();
    async fn bounded(pipe: impl tokio::io::AsyncRead + Unpin) -> std::io::Result<Vec<u8>> {
        use tokio::io::AsyncReadExt;
        let mut out = Vec::new();
        pipe.take(128 * 1024 + 1).read_to_end(&mut out).await?;
        if out.len() > 128 * 1024 {
            return Err(std::io::Error::other("client output limit"));
        }
        Ok(out)
    }
    let (out, err) = (proc.stdout.take().unwrap(), proc.stderr.take().unwrap());
    let (status, out, err) = tokio::time::timeout(Duration::from_secs(45), async {
        tokio::try_join!(proc.wait(), bounded(out), bounded(err))
    })
    .await
    .expect("bounded local client deadline")
    .unwrap();
    if model == super::AUTO {
        assert!(!status.success(), "disabled route unexpectedly succeeded");
        let evidence = [String::from_utf8_lossy(&out), String::from_utf8_lossy(&err)].join("\n");
        assert!(
            evidence.contains("does not support tools or tool results"),
            "missing specific tool refusal"
        );
        return;
    }
    assert!(
        status.success(),
        "offline control failed: exit={status}, stdout={} stderr={}",
        out.len(),
        err.len()
    );
    let mut completed_text = 0;
    let mut completed_turns = 0;
    let mut catalog_warnings = 0;
    for line in std::str::from_utf8(&out).unwrap().lines() {
        let event: serde_json::Value = serde_json::from_str(line).expect("expected CLI JSONL");
        match event["type"].as_str() {
            Some("item.completed") => {
                let item = &event["item"];
                match item["type"].as_str() {
                    Some("agent_message") => {
                        assert!(item["text"] == "323", "wrong final synthetic answer");
                        completed_text += 1;
                    }
                    Some("error") => {
                        // This CLI exposes an unknown-model catalog warning as an error item;
                        // don't suppress other errors or substitute a real model for the fixture.
                        let message = item["message"]
                            .as_str()
                            .expect("expected client diagnostic");
                        assert_eq!(completed_text, 0);
                        assert!(message == format!("Model metadata for `{model}` not found. Defaulting to fallback metadata; this can degrade performance and cause issues."), "unexpected client diagnostic");
                        catalog_warnings += 1;
                    }
                    _ => panic!("unexpected completed item in fixed-text control"),
                }
            }
            Some("turn.completed") => {
                assert_eq!(completed_text, 1);
                completed_turns += 1;
            }
            Some("error" | "turn.failed") => panic!("unexpected error in offline control"),
            _ => {}
        }
    }
    assert!(catalog_warnings <= 1);
    assert_eq!((completed_text, completed_turns), (1, 1));
}
