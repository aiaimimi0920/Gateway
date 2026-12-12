//! Resolve the AI Studio HTTP worker without trusting relative or preloaded launch state.
use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use tokio::process::Command;

const WORKER: &str = "scripts/aistudio-http-worker.mjs";

fn desktop_managed() -> bool {
    env::var("GATEWAY_DESKTOP_MANAGED").as_deref() == Ok("1")
}

fn managed_node(configured: Option<OsString>, search: Option<&OsStr>) -> Option<PathBuf> {
    if let Some(value) = configured {
        let file = PathBuf::from(value);
        return (file.is_absolute() && file.is_file()).then_some(file);
    }
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    env::split_paths(search?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn bundled_worker(root: &Path) -> Option<PathBuf> {
    let entry = root.join(WORKER);
    let expected = root.canonicalize().ok()?.join(WORKER);
    (entry.is_file() && entry.canonicalize().ok()? == expected).then_some(entry)
}

fn managed_command(node: &Path, script: &Path) -> Command {
    let mut command = Command::new(node);
    command
        .arg(script)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH");
    command
}

pub(super) fn prepare() -> Option<(Command, PathBuf)> {
    let exe = env::current_exe().ok();
    let root = exe.as_deref().and_then(Path::parent);
    let configured = env::var_os("AISTUDIO_HTTP_NODE_BIN");
    if desktop_managed() {
        // A packaged desktop instance never falls back to a build-tree worker or relative node.
        let script = bundled_worker(root?)?;
        let node = managed_node(configured, env::var_os("PATH").as_deref())?;
        return Some((managed_command(&node, &script), script));
    }
    // Preserve the server and source-development launch contract.
    let script = root
        .map(|dir| dir.join(WORKER))
        .filter(|entry| entry.is_file())
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(WORKER));
    let mut command = Command::new(configured.unwrap_or_else(|| "node".into()));
    command.arg(&script);
    Some((command, script))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_launch_does_not_fall_back_to_source_or_relative_node() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(bundled_worker(root), Some(root.join(WORKER)));
        assert!(bundled_worker(&root.join("tools")).is_none());
        assert!(managed_node(None, Some(OsStr::new("."))).is_none());
        assert!(managed_node(Some("node".into()), env::var_os("PATH").as_deref()).is_none());
        let exe = env::current_exe().unwrap();
        assert_eq!(managed_node(Some(exe.clone().into()), None), Some(exe));
    }

    #[test]
    fn managed_worker_never_takes_arguments_or_inherited_preloads() {
        let command = managed_command(Path::new("unused"), Path::new(WORKER));
        let cmd = command.as_std();
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), [OsStr::new(WORKER)]);
        for name in ["NODE_OPTIONS", "NODE_PATH"] {
            assert!(cmd
                .get_envs()
                .any(|(key, val)| key == name && val.is_none()));
        }
    }
}
