//! Native Rust two-phase manual-login browser launcher and loopback CDP cookie reader.
//!
//! Phase 1 opens a dedicated, isolated temporary Chrome/Edge profile with zero automation or
//! debugging flags so the user completes an ordinary interactive sign-in and closes the window.
//! Phase 2 briefly re-opens that same isolated profile bound to `127.0.0.1:<port>`, verifies
//! browser PID ownership via CDP, reads cookies in memory, closes the browser, and deletes the
//! temporary profile directory.

#[path = "manual_browser_cdp/cdp_client.rs"]
mod cdp_client;

use crate::upstream::producer_browser_worker_tree::ProcessTreeGuard;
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

impl CdpCookie {
    /// Filters live browser profile cookies to entries matching `google_web_json/cookies.rs`
    /// RFC-6265 unquoted `cookie-octet` and scope rules so ancillary JS cookies (e.g. `g_state`)
    /// are ignored instead of failing the entire sign-in import.
    pub(crate) fn is_admissible_web_cookie(&self, now: f64, limit_canvas_wire: bool) -> bool {
        let domain = self.domain.to_ascii_lowercase();
        let pair_len = self.name.len() + 1 + self.value.len();
        let canvas_wire_len = pair_len
            + 7
            + self.path.len()
            + if domain.starts_with('.') {
                9 + domain.len()
            } else {
                0
            }
            + if self.secure { 8 } else { 0 };
        !self.partitioned
            && !self.name.is_empty()
            && self.name.len() <= 256
            && self
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
            && self.value.len() <= 8192
            && (!limit_canvas_wire || canvas_wire_len <= 8192)
            && self
                .value
                .bytes()
                .all(|b| (0x21..=0x7e).contains(&b) && !b";,\"\\".contains(&b))
            && self.path.starts_with('/')
            && self.path.len() <= 2048
            && !self
                .path
                .bytes()
                .any(|b| b < 0x20 || b == 0x7f || b == b';')
            && (self.expires == -1.0 || (self.expires > now && self.expires <= 253402300799.0))
            && self
                .same_site
                .as_deref()
                .is_none_or(|s| matches!(s, "Strict" | "Lax" | "None"))
            && (!(self.name.starts_with("__Secure-") || self.name.starts_with("__Host-"))
                || self.secure)
            && (!self.name.starts_with("__Host-") || (!domain.starts_with('.') && self.path == "/"))
    }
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

fn browser_args(
    profile_dir: &Path,
    target_url: &str,
    import_port: Option<u16>,
) -> Result<Vec<String>, &'static str> {
    // Rust canonicalizes Windows paths to \\?\C:\... . Chromium can create Preferences
    // there but lose persistent site state on restart. Only change the launch spelling;
    // keep the canonical path for ownership checks and cleanup.
    if !profile_dir.is_absolute() {
        return Err("profile_not_absolute");
    }
    let path = profile_dir.to_str().ok_or("profile_path_encoding")?;
    #[cfg(windows)]
    let path = {
        use std::path::{Component, Prefix};
        let local = path.strip_prefix(r"\\?\").unwrap_or(path);
        if !matches!(Path::new(local).components().next(),
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)))
        {
            return Err("profile_not_local_disk");
        }
        local
    };
    let launch = Path::new(path);
    if !launch.is_absolute() || launch.canonicalize().as_deref().ok() != Some(profile_dir) {
        return Err("profile_identity_changed");
    }
    let mut args = vec![
        format!("--user-data-dir={path}"),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-background-mode".to_string(),
    ];
    if let Some(port) = import_port {
        args.push("--remote-debugging-address=127.0.0.1".to_string());
        args.push(format!("--remote-debugging-port={port}"));
    }
    args.push(target_url.to_string());
    Ok(args)
}

fn allocate_loopback_port() -> Result<u16, &'static str> {
    let listener =
        std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "loopback_port_bind_failed")?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|_| "loopback_port_addr_failed")
}

fn spawn_browser(
    executable: &Path,
    args: &[String],
) -> Result<(Child, ProcessTreeGuard), &'static str> {
    let mut cmd = Command::new(executable);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut tree = ProcessTreeGuard::prepare(&mut cmd).map_err(|_| "browser_spawn_failed")?;
    let mut child = cmd.spawn().map_err(|_| "browser_spawn_failed")?;
    if tree.attach(&child).is_err() {
        tree.terminate();
        let _ = child.start_kill();
        return Err("browser_spawn_failed");
    }
    Ok((child, tree))
}

async fn terminate_child(
    child: &mut Child,
    tree: &mut ProcessTreeGuard,
) -> Result<(), &'static str> {
    tree.terminate();
    if child
        .try_wait()
        .map_err(|_| "browser_exit_check_failed")?
        .is_none()
    {
        child
            .start_kill()
            .map_err(|_| "browser_termination_failed")?;
    }
    tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .map_err(|_| "browser_exit_timeout")?
        .map_err(|_| "browser_exit_check_failed")?;
    Ok(())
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
    let Some(suffix) = name.strip_prefix("aistudio-login-") else {
        return Err("profile_outside_owned_root");
    };
    if profile_dir.parent() != Some(canonical_root)
        || !Uuid::parse_str(suffix).is_ok_and(|id| id.hyphenated().to_string() == suffix)
    {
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

async fn cleanup_owned_profile(
    canonical_root: &Path,
    profile_dir: &Path,
) -> Result<(), &'static str> {
    for _ in 0..16 {
        if !profile_dir
            .try_exists()
            .map_err(|_| "profile_stat_failed")?
        {
            return Ok(());
        }
        verify_owned_profile_path(canonical_root, profile_dir)?;
        match tokio::fs::remove_dir_all(profile_dir).await {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err("profile_cleanup_failed")
}

struct OwnedProfileGuard {
    canonical_root: PathBuf,
    profile_dir: PathBuf,
    cleaned: bool,
}

impl OwnedProfileGuard {
    async fn finish(mut self) -> Result<(), &'static str> {
        let res = cleanup_owned_profile(&self.canonical_root, &self.profile_dir).await;
        if res.is_ok() {
            self.cleaned = true;
        }
        res
    }
}

impl Drop for OwnedProfileGuard {
    fn drop(&mut self) {
        if self.cleaned {
            return;
        }
        let root = self.canonical_root.clone();
        let dir = self.profile_dir.clone();
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move {
                let _ = cleanup_owned_profile(&root, &dir).await;
            });
            return;
        }
        let _ = std::thread::Builder::new()
            .name("cdp-profile-cleanup".into())
            .spawn(move || {
                if verify_owned_profile_path(&root, &dir).is_ok() {
                    let _ = std::fs::remove_dir_all(&dir);
                }
            });
    }
}

async fn create_owned_profile(canonical_root: &Path) -> Result<PathBuf, &'static str> {
    // Other logins may share this root. Only a successful create grants cleanup authority.
    let profile = canonical_root.join(format!("aistudio-login-{}", Uuid::new_v4()));
    tokio::fs::create_dir(&profile)
        .await
        .map_err(|_| "profile_mkdir_failed")?;
    Ok(profile)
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
    let profile_dir = create_owned_profile(&canonical_root).await?;
    let profile_guard = OwnedProfileGuard {
        canonical_root: canonical_root.clone(),
        profile_dir: profile_dir.clone(),
        cleaned: false,
    };

    let result = async {
        let (mut manual_child, mut manual_tree) = spawn_browser(
            &executable,
            &browser_args(&profile_dir, options.target_url, None)?,
        )?;
        let manual_exit = tokio::time::timeout(options.manual_timeout, manual_child.wait()).await;
        match manual_exit {
            Ok(Ok(status)) if status.success() => {}
            _ => {
                terminate_child(&mut manual_child, &mut manual_tree).await?;
                return Err("manual_browser_failed_or_timed_out");
            }
        }
        drop(manual_tree);

        let port = allocate_loopback_port()?;
        let (mut import_child, mut import_tree) = spawn_browser(
            &executable,
            &browser_args(&profile_dir, options.target_url, Some(port))?,
        )?;
        let Some(pid) = import_child.id() else {
            terminate_child(&mut import_child, &mut import_tree).await?;
            return Err("import_browser_pid_missing");
        };

        let cookies = cdp_client::read_owned_browser_cookies(
            port,
            pid,
            options.wait_origin,
            &mut import_child,
        )
        .await;
        // Browser.close needs time to flush the owned profile and release its files.
        let _ = tokio::time::timeout(Duration::from_secs(3), import_child.wait()).await;
        terminate_child(&mut import_child, &mut import_tree).await?;
        cookies
    }
    .await;

    profile_guard.finish().await?;
    result
}

#[cfg(all(test, windows))]
#[path = "manual_browser_cdp/profile_persistence_tests.rs"]
mod profile_persistence_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn owned_profile_verification_and_cleanup_stay_inside_canonical_root() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-temp")
            .join(format!("gw-cdp-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&base).unwrap();
        let root = std::fs::canonicalize(&base).unwrap();
        let owned = create_owned_profile(&root).await.unwrap();
        std::fs::write(owned.join("Cookies"), b"stub").unwrap();
        let concurrent = create_owned_profile(&root).await.unwrap();
        cleanup_owned_profile(&root, &concurrent).await.unwrap();
        assert_eq!(std::fs::read(owned.join("Cookies")).unwrap(), b"stub");

        assert!(verify_owned_profile_path(&root, &owned).is_ok());
        let foreign = root.join("not-owned-prefix");
        std::fs::create_dir(&foreign).unwrap();
        assert!(verify_owned_profile_path(&root, &foreign).is_err());
        let same_prefix_non_uuid = root.join("aistudio-login-backup");
        std::fs::create_dir(&same_prefix_non_uuid).unwrap();
        assert!(verify_owned_profile_path(&root, &same_prefix_non_uuid).is_err());

        cleanup_owned_profile(&root, &owned).await.unwrap();
        assert!(!owned.exists());
        assert!(same_prefix_non_uuid.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn normal_login_has_no_automation_or_debugging_flags() {
        let profile = std::fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap();
        let login = browser_args(&profile, "https://gemini.google.com/app", None).unwrap();
        assert!(login
            .iter()
            .all(|arg| !arg.contains("automation") && !arg.contains("debugging")));
        assert!(login.contains(&"--disable-background-mode".into()));
        let capture = browser_args(&profile, "https://gemini.google.com/app", Some(9123)).unwrap();
        assert_eq!(login[0], capture[0]);
        let launched = Path::new(login[0].strip_prefix("--user-data-dir=").unwrap());
        assert_eq!(launched.canonicalize().unwrap(), profile);
        #[cfg(windows)]
        assert!(!launched.to_str().unwrap().starts_with(r"\\?\"));
        assert!(capture.contains(&"--remote-debugging-address=127.0.0.1".into()));
        assert!(capture.contains(&"--remote-debugging-port=9123".into()));
    }

    #[test]
    fn browser_launch_rejects_missing_or_relative_profile() {
        let missing = std::env::temp_dir().join(Uuid::new_v4().to_string());
        for (path, reason) in [
            (missing.as_path(), "profile_identity_changed"),
            (Path::new("."), "profile_not_absolute"),
        ] {
            for port in [None, Some(9123)] {
                assert_eq!(browser_args(path, "about:blank", port).unwrap_err(), reason);
            }
        }
    }
}
