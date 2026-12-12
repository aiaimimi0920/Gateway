//! Windows opt-in regression for Chromium opening a canonicalized, Gateway-owned directory.
use super::*;
use axum::{
    http::{header, HeaderMap},
    response::Html,
    routing::get,
    Router,
};

#[test]
fn profile_argument_rejects_non_disk_namespaces_before_filesystem_access() {
    for path in [r"\\?\UNC\server\share\profile", r"\\.\device\profile"] {
        assert_eq!(
            browser_args(Path::new(path), "about:blank", None).unwrap_err(),
            "profile_not_local_disk"
        );
    }
}

async fn load(executable: &Path, profile: &Path, target: &str) -> std::io::Result<String> {
    // Both phases share the same profile argument. Use dump-dom for a normal exit
    // without enabling a debugging endpoint or reading any browser database.
    let args = browser_args(profile, target, None).map_err(std::io::Error::other)?;
    let output = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new(executable)
            .args([
                "--headless",
                "--dump-dom",
                "--disable-background-networking",
            ])
            .args(args)
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await??;
    if !output.status.success() {
        return Err(std::io::Error::other("fixture browser failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[tokio::test]
#[ignore = "Requires installed Chrome/Edge. Only opens a loopback test page in a new profile."]
async fn chromium_reopens_owned_profile_with_persistent_site_state() {
    let executable = resolve_browser_executable("GATEWAY_TEST_CHROMIUM").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route(
            "/start",
            get(|| async {
                (
                    [(
                        header::SET_COOKIE,
                        "continuity=fixture; Path=/; Max-Age=300; HttpOnly",
                    )],
                    Html("<p>fixture-started</p>"),
                )
            }),
        )
        .route(
            "/check",
            get(|headers: HeaderMap| async move {
                if headers
                    .get(header::COOKIE)
                    .is_some_and(|v| v == "continuity=fixture")
                {
                    Html("<p>fixture-restored</p>")
                } else {
                    Html("<p>fixture-lost</p>")
                }
            }),
        );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-temp");
    std::fs::create_dir_all(&base).unwrap();
    let root = base.canonicalize().unwrap();
    let profile = root.join(format!("aistudio-login-测试 profile {}", Uuid::new_v4()));
    std::fs::create_dir(&profile).unwrap();
    let first = load(&executable, &profile, &format!("{origin}/start")).await;
    let second = load(&executable, &profile, &format!("{origin}/check")).await;
    server.abort();
    cleanup_owned_profile(&root, &profile).await.unwrap();
    assert!(first.unwrap().contains("fixture-started"));
    assert!(second.unwrap().contains("fixture-restored"));
}
