//! Native Rust two-phase manual-login browser launcher and loopback CDP cookie reader.
//!
//! Phase 1 opens a dedicated, isolated temporary Chrome/Edge profile with zero automation or
//! debugging flags so the user completes an ordinary interactive sign-in and closes the window.
//! Phase 2 briefly re-opens that same isolated profile bound to `127.0.0.1:<port>`, verifies
//! browser PID ownership via CDP, reads cookies in memory, closes the browser, and deletes the
//! temporary profile directory.

#[path = "manual_browser_cdp/cdp_client.rs"]
mod cdp_client;

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::{Child, Command};
use uuid::Uuid;

const DEFAULT_BROWSER_CANDIDATES: [&str; 3] = [
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
];

#[derive(Clone, Debug)]
pub(crate) struct CdpCookie {
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) domain: String,
    pub(crate) path: String,
    pub(crate) expires: f64,
    pub(crate) secure: bool,
    pub(crate) http_only: bool,
    pub(crate) same_site: Option<String>,
    pub(crate) partitioned: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportedWebCookie<'a> {
    pub(crate) name: &'a str,
    pub(crate) value: &'a str,
    pub(crate) domain: &'a str,
    pub(crate) path: &'a str,
    pub(crate) expires: f64,
    pub(crate) secure: bool,
    pub(crate) http_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) same_site: Option<&'a str>,
}

impl<'a> From<&'a CdpCookie> for ExportedWebCookie<'a> {
    fn from(cookie: &'a CdpCookie) -> Self {
        Self {
            name: &cookie.name,
            value: &cookie.value,
            domain: &cookie.domain,
            path: &cookie.path,
            expires: cookie.expires,
            secure: cookie.secure,
            http_only: cookie.http_only,
            same_site: cookie.same_site.as_deref(),
        }
    }
}

pub(crate) struct ManualBrowserCaptureOptions<'a> {
    pub(crate) executable_env: &'a str,
    pub(crate) target_url: &'a str,
    pub(crate) temp_root: PathBuf,
    pub(crate) wait_origin: Option<&'a str>,
    pub(crate) manual_timeout: Duration,
}

pub(crate) fn resolve_browser_executable(executable_env: &str) -> Option<PathBuf> {
    if let Some(override_path) = std::env::var_os(executable_env)
        .map(PathBuf::from)
        .filter(|path| path.is_file())
    {
        return Some(override_path);
    }
    DEFAULT_BROWSER_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

fn manual_login_args(profile_dir: &Path, target_url: &str) -> Vec<String> {
    vec![
        format!("--user-data-dir={}", profile_dir.display()),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-background-mode".to_string(),
        target_url.to_string(),
    ]
}

fn cookie_import_args(profile_dir: &Path, target_url: &str, port: u16) -> Vec<String> {
    vec![
        format!("--user-data-dir={}", profile_dir.display()),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-background-mode".to_string(),
        "--remote-debugging-address=127.0.0.1".to_string(),
        format!("--remote-debugging-port={port}"),
        target_url.to_string(),
    ]
}

fn allocate_loopback_port() -> Result<u16, &'static str> {
    let listener =
        std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "loopback_port_bind_failed")?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|_| "loopback_port_addr_failed")
}

fn spawn_browser(executable: &Path, args: &[String]) -> Result<Child, &'static str> {
    Command::new(executable)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "browser_spawn_failed")
}

async fn terminate_child(child: &mut Child) {
    if child.try_wait().ok().flatten().is_none() {
        let _ = child.kill().await;
    }
    let _ = tokio::time::timeout(Duration::from_secs(5), child.wait()).await;
}

fn verify_owned_profile_path(
    canonical_root: &Path,
    profile_dir: &Path,
) -> Result<(), &'static str> {
    if !canonical_root.is_absolute() || !profile_dir.is_absolute() {
        return Err("profile_not_absolute");
    }
    let Some(name) = profile_dir.file_name().and_then(|s| s.to_str()) else {
        return Err("profile_name_invalid");
    };
    if profile_dir.parent() != Some(canonical_root) || !name.starts_with("aistudio-login-") {
        return Err("profile_outside_owned_root");
    }
    let meta = std::fs::symlink_metadata(profile_dir).map_err(|_| "profile_stat_failed")?;
    if meta.file_type().is_symlink() {
        return Err("profile_symlink_rejected");
    }
    let resolved = std::fs::canonicalize(profile_dir).map_err(|_| "profile_canonicalize_failed")?;
    if resolved != profile_dir {
        return Err("profile_identity_changed");
    }
    Ok(())
}

async fn cleanup_owned_profile(canonical_root: &Path, profile_dir: &Path) {
    if !profile_dir.exists() || verify_owned_profile_path(canonical_root, profile_dir).is_err() {
        return;
    }
    for _ in 0..6 {
        if tokio::fs::remove_dir_all(profile_dir).await.is_ok() || !profile_dir.exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

pub(crate) async fn capture_manual_login_cookies(
    options: ManualBrowserCaptureOptions<'_>,
) -> Result<Vec<CdpCookie>, &'static str> {
    if !options.temp_root.is_absolute() {
        return Err("temp_root_not_absolute");
    }
    let executable =
        resolve_browser_executable(options.executable_env).ok_or("browser_not_found")?;

    tokio::fs::create_dir_all(&options.temp_root)
        .await
        .map_err(|_| "temp_root_mkdir_failed")?;
    let canonical_root =
        std::fs::canonicalize(&options.temp_root).map_err(|_| "temp_root_canonicalize_failed")?;
    let profile_dir = canonical_root.join(format!("aistudio-login-{}", Uuid::new_v4()));
    tokio::fs::create_dir(&profile_dir)
        .await
        .map_err(|_| "profile_mkdir_failed")?;

    let result = async {
        let mut manual_child = spawn_browser(
            &executable,
            &manual_login_args(&profile_dir, options.target_url),
        )?;
        let manual_exit = tokio::time::timeout(options.manual_timeout, manual_child.wait()).await;
        match manual_exit {
            Ok(Ok(status)) if status.success() => {}
            _ => {
                terminate_child(&mut manual_child).await;
                return Err("manual_browser_failed_or_timed_out");
            }
        }

        let port = allocate_loopback_port()?;
        let mut import_child = spawn_browser(
            &executable,
            &cookie_import_args(&profile_dir, options.target_url, port),
        )?;
        let Some(pid) = import_child.id() else {
            terminate_child(&mut import_child).await;
            return Err("import_browser_pid_missing");
        };

        let cookies = cdp_client::read_owned_browser_cookies(
            port,
            pid,
            options.wait_origin,
            &mut import_child,
        )
        .await;
        terminate_child(&mut import_child).await;
        cookies
    }
    .await;

    cleanup_owned_profile(&canonical_root, &profile_dir).await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn owned_profile_verification_and_cleanup_stay_inside_canonical_root() {
        let base = std::env::temp_dir().join(format!("gw-cdp-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&base).unwrap();
        let root = std::fs::canonicalize(&base).unwrap();
        let owned = root.join(format!("aistudio-login-{}", Uuid::new_v4()));
        std::fs::create_dir(&owned).unwrap();
        std::fs::write(owned.join("Cookies"), b"stub").unwrap();

        assert!(verify_owned_profile_path(&root, &owned).is_ok());
        let foreign = root.join("not-owned-prefix");
        std::fs::create_dir(&foreign).unwrap();
        assert!(verify_owned_profile_path(&root, &foreign).is_err());

        cleanup_owned_profile(&root, &owned).await;
        assert!(!owned.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
