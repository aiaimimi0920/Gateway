//! Reuse only the manually confirmed, empty operator workspace. No trust flag or HTTP path input.
use super::Result;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

const BASE: &str = "C:/Users/Public/nas_home/AI/GameEditor/linshi";

pub(super) fn check_ancestors(work: &Path) -> Result<()> {
    for ancestor in work.ancestors() {
        for name in [
            ".cursor",
            ".agents",
            ".claude",
            "AGENTS.md",
            "CLAUDE.md",
            ".cursorrules",
            ".mcp.json",
            ".git",
        ] {
            if ancestor
                .join(name)
                .try_exists()
                .map_err(|_| "could not check workspace")?
            {
                return Err("working directory inherits existing agent configuration");
            }
        }
    }
    Ok(())
}

fn plain(path: &Path) -> Result<fs::Metadata> {
    let m = fs::symlink_metadata(path).map_err(|_| "missing confirmed workspace component")?;
    if m.file_attributes() & 0x400 != 0 {
        return Err("workspace reparse points are forbidden");
    }
    Ok(m)
}

// Do not deserialize authInfo, identity, chats or other client state.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Policy {
    approval_mode: String,
    max_mode: bool,
    #[serde(default)]
    auto_accept_web_search: bool,
    permissions: Value,
    sandbox: Value,
}

fn check_policy(reader: impl Read) -> Result<()> {
    let mut bytes = Vec::new();
    reader
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|_| "unreadable CLI policy")?;
    if bytes.len() > 65536 {
        return Err("oversize CLI policy");
    }
    let p: Policy = serde_json::from_slice(&bytes).map_err(|_| "invalid CLI policy")?;
    if p.approval_mode != "allowlist"
        || p.max_mode
        || p.auto_accept_web_search
        || p.permissions
            != json!({"allow":[],"deny":["Shell(*)","Read(**)","Write(**)","WebFetch(*)","Mcp(*:*)"]})
        || p.sandbox != json!({"mode":"enabled","readBoundary":"workspace"})
    {
        return Err("isolated CLI policy changed");
    }
    Ok(())
}

fn root_from_id(id: &str) -> Result<PathBuf> {
    if id.len() != 12
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("expected a 12-digit lowercase hexadecimal trust run ID, not a path");
    }
    Ok(Path::new(BASE).join(format!("cursor-trust-{id}")))
}

pub(super) struct Confirmed(PathBuf);

impl Confirmed {
    pub(super) fn open(id: &str) -> Result<Self> {
        let value = Self(root_from_id(id)?);
        value.validate()?;
        Ok(value)
    }

    pub(super) fn work(&self) -> PathBuf {
        self.0.join("candidate")
    }
    pub(super) fn home(&self) -> PathBuf {
        self.0.join("home")
    }

    pub(super) fn validate(&self) -> Result<()> {
        let work = self.work();
        let home = self.home();
        let config = home.join(".cursor");
        for dir in work.ancestors().chain([home.as_path(), config.as_path()]) {
            if !plain(dir)?.is_dir() {
                return Err("expected a regular workspace directory");
            }
        }
        check_ancestors(&work)?;
        if fs::read_dir(work)
            .map_err(|_| "unreadable candidate")?
            .next()
            .is_some()
        {
            return Err("confirmed candidate must remain empty");
        }
        for (dir, allowed) in [
            (&home, &[".cursor"][..]),
            (
                &config,
                &[
                    "agent-cli-state.json",
                    "ai-tracking",
                    "chats",
                    "cli-config.json",
                    "projects",
                    "skills-cursor",
                    "statsig-cache.json",
                ][..],
            ),
        ] {
            for entry in fs::read_dir(dir).map_err(|_| "unreadable isolated home")? {
                let entry = entry.map_err(|_| "unreadable isolated entry")?;
                if !entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| allowed.contains(&name))
                {
                    return Err("unexpected isolated CLI home entry");
                }
                plain(&entry.path())?;
            }
        }
        let policy = config.join("cli-config.json");
        if !plain(&policy)?.is_file() {
            return Err("missing isolated CLI policy");
        }
        check_policy(fs::File::open(policy).map_err(|_| "unreadable CLI policy")?)
    }

    // The claim is deliberately retained on exit, timeout, crash or uncertain delivery.
    pub(super) fn claim(&self) -> Result<()> {
        fs::File::create_new(self.0.join("fixed-question.claim"))
            .map(|_| ())
            .map_err(|_| "trust run already consumed or not writable; do not retry")
    }
}

#[test]
fn confirmed_workspace_rejects_unbound_paths_and_permission_drift() {
    assert!(root_from_id("0123456789ab").is_ok());
    for id in ["", "../candidate", "0123456789AB", "C:\\candidate"] {
        assert!(root_from_id(id).is_err());
    }
    let valid = json!({"approvalMode":"allowlist","maxMode":false,"permissions":{"allow":[],"deny":["Shell(*)","Read(**)","Write(**)","WebFetch(*)","Mcp(*:*)"]},"sandbox":{"mode":"enabled","readBoundary":"workspace"}});
    assert!(check_policy(valid.to_string().as_bytes()).is_ok());
    for (path, value) in [
        ("/maxMode", json!(true)),
        ("/permissions/allow", json!(["Shell(*)"])),
        ("/sandbox/mode", json!("disabled")),
    ] {
        let mut bad = valid.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(check_policy(bad.to_string().as_bytes()).is_err());
    }
}

#[test]
fn confirmed_workspace_requires_empty_candidate_and_claims_once() {
    let w =
        Confirmed(Path::new(BASE).join(format!("cursor-workspace-test-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&w.0).unwrap();
    fs::create_dir(w.work()).unwrap();
    fs::create_dir_all(w.home().join(".cursor")).unwrap();
    let policy = json!({"approvalMode":"allowlist","maxMode":false,"permissions":{"allow":[],"deny":["Shell(*)","Read(**)","Write(**)","WebFetch(*)","Mcp(*:*)"]},"sandbox":{"mode":"enabled","readBoundary":"workspace"}});
    fs::write(w.home().join(".cursor/cli-config.json"), policy.to_string()).unwrap();
    w.validate().unwrap();
    w.claim().unwrap();
    assert!(w.claim().is_err());
    fs::write(w.work().join("unexpected.txt"), b"synthetic").unwrap();
    assert!(w.validate().is_err());
}
