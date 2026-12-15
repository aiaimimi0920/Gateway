use super::*;

const AUTHORIZATION: &str =
    "https://auth.openai.com/oauth/authorize?state=test&code_challenge=test";

#[test]
fn luma_allows_only_the_mcp_authorization_endpoint() {
    assert!(allowed(
        &Url::parse("https://agents.lumalabs.ai/mcp/oauth/authorize?state=synthetic").unwrap()
    ));
    for value in [
        "http://agents.lumalabs.ai/mcp/oauth/authorize",
        "https://agents.lumalabs.ai:444/mcp/oauth/authorize",
        "https://agents.lumalabs.ai.evil.invalid/mcp/oauth/authorize",
        "https://user:secret@agents.lumalabs.ai/mcp/oauth/authorize",
        "https://agents.lumalabs.ai/mcp/oauth/authorize#private",
        "https://agents.lumalabs.ai/mcp",
        "https://auth.lumalabs.ai/oauth2/token",
        "https://agents.lumalabs.ai/mcp/oauth/%61uthorize",
    ] {
        assert!(!allowed(&Url::parse(value).unwrap()), "{value}");
    }
}

#[test]
fn naccount_allows_only_official_auth_and_account_brand_origins() {
    for valid in [
        "https://auth.aiaimimi.com/oauth2/v1/authorize?client_id=abc&state=xyz",
        "https://auth.aiaimimi.com/login?state=xyz",
        "https://auth.aiaimimi.com/account",
        "https://auth.aiaimimi.com/oauth2/v1/logout?client_id=abc&state=xyz",
        "https://account.aiaimimi.com/",
    ] {
        assert!(allowed(&Url::parse(valid).unwrap()), "{valid}");
    }
    for invalid in [
        "https://naccount-auth.aiaimimi.com/login?state=xyz",
        "https://account.aiaimimi.com/?state=probe",
        "https://account.aiaimimi.com/oauth2/v1/authorize",
        "http://auth.aiaimimi.com/oauth2/v1/authorize",
        "https://auth.aiaimimi.com:444/account",
        "https://auth.aiaimimi.com/oauth2/v1/token",
        "https://auth.aiaimimi.com.evil.invalid/account",
        "https://user:pw@auth.aiaimimi.com/account",
        "https://auth.aiaimimi.com/account#secret",
    ] {
        assert!(!allowed(&Url::parse(invalid).unwrap()), "{invalid}");
    }
}

#[test]
fn nous_allows_only_the_fixed_device_authorization_origin() {
    let url = Url::parse("https://portal.nousresearch.com/device?user_code=ABCD").unwrap();
    assert!(allowed(&url));
    assert_eq!(
        browser_command(&url).get_args().last().unwrap(),
        url.as_str()
    );
    for value in [
        "http://portal.nousresearch.com/device",
        "https://portal.nousresearch.com:444/device",
        "https://portal.nousresearch.com.evil.invalid/device",
        "https://user:secret@portal.nousresearch.com/device",
        "https://portal.nousresearch.com/device#private",
    ] {
        assert!(!allowed(&Url::parse(value).unwrap()), "{value}");
    }
    let long = format!(
        "https://portal.nousresearch.com/device?code={}",
        "x".repeat(4096)
    );
    assert!(!allowed(&Url::parse(&long).unwrap()));
}

#[test]
fn allows_only_the_exact_https_authorization_endpoint() {
    assert!(allowed(&Url::parse(AUTHORIZATION).unwrap()));
    assert!(allowed(
        &Url::parse("https://auth.openai.com:443/oauth/authorize").unwrap()
    ));
    for value in [
        "http://auth.openai.com/oauth/authorize",
        "https://auth.openai.com:444/oauth/authorize",
        "https://auth.openai.com.evil.example/oauth/authorize",
        "https://auth.openai.com./oauth/authorize",
        "https://user:secret@auth.openai.com/oauth/authorize",
        "https://auth.openai.com/oauth/token",
        "https://auth.openai.com/oauth/%61uthorize",
        "https://auth.openai.com/oauth/authorize#fragment",
        "file:///tmp/oauth/authorize",
        "javascript:alert(1)",
    ] {
        assert!(!allowed(&Url::parse(value).unwrap()), "{value}");
    }
    let long = format!("{AUTHORIZATION}&extra={}", "x".repeat(8192));
    assert!(!allowed(&Url::parse(&long).unwrap()));
}

#[test]
fn workbuddy_authorization_only_opens_the_bound_regional_login_page() {
    for (site, platform) in [("cn", "workbuddy"), ("ai", "workbuddy-ai")] {
        let raw = format!("https://www.workbuddy.{site}/login?state=x%2F1&platform={platform}");
        assert!(allowed(&Url::parse(&raw).unwrap()));
        for other in [
            format!("{raw}&state=y"),
            format!("{raw}#x"),
            format!("{raw}&next=https://evil.invalid"),
            raw.replace("/login", "/other"),
            raw.replace("/login", ":8080/login"),
            raw.replace("platform=", "platform=other"),
            raw.replace("www.", "user@www."),
        ] {
            assert!(!allowed(&Url::parse(&other).unwrap()));
        }
    }
}

#[test]
fn rejects_overlap_and_joins_the_worker_on_exit() {
    let browser = AuthorizationBrowser::default();
    let (sent, received) = std::sync::mpsc::channel();
    assert!(browser.spawn(move |stopping| {
        while !stopping.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(5));
        }
        sent.send(()).unwrap();
    }));
    assert!(!browser.spawn(|_| panic!("overlapping launch")));
    browser.stop();
    received.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(browser.launch.lock().unwrap().worker.is_none());
    assert!(!browser.spawn(|_| panic!("launch after exit")));
}

#[test]
fn antigravity_allows_only_the_official_google_authorization_endpoint() {
    assert!(allowed(
        &Url::parse("https://accounts.google.com/o/oauth2/v2/auth?state=synthetic").unwrap()
    ));
    for value in [
        "http://accounts.google.com/o/oauth2/v2/auth",
        "https://accounts.google.com.evil.invalid/o/oauth2/v2/auth",
        "https://accounts.google.com:444/o/oauth2/v2/auth",
        "https://accounts.google.com/o/oauth2/v2/token",
        "https://user:secret@accounts.google.com/o/oauth2/v2/auth",
        "https://accounts.google.com/o/oauth2/v2/auth#fragment",
    ] {
        assert!(!allowed(&Url::parse(value).unwrap()), "{value}");
    }
}

#[test]
fn gemini_allows_only_the_plain_official_app_in_the_system_browser() {
    let url = Url::parse("https://gemini.google.com/app").unwrap();
    assert!(allowed(&url));
    assert_eq!(
        browser_command(&url).get_args().last().unwrap(),
        url.as_str()
    );
    for value in [
        "http://gemini.google.com/app",
        "https://gemini.google.com.evil.invalid/app",
        "https://gemini.google.com:444/app",
        "https://gemini.google.com/u/1/app",
        "https://user:secret@gemini.google.com/app",
        "https://gemini.google.com/app?authuser=1",
        "https://gemini.google.com/app#secret",
    ] {
        assert!(!allowed(&Url::parse(value).unwrap()), "{value}");
    }
}

#[test]
fn freebuff_allows_only_the_exact_approval_origin() {
    for value in [
        "https://freebuff.com/",
        "https://freebuff.com/login?code=synthetic",
        "https://freebuff.com:443/approve?code=synthetic",
    ] {
        assert!(allowed(&Url::parse(value).unwrap()), "{value}");
    }
    for value in [
        "http://freebuff.com/login",
        "https://freebuff.com:444/login",
        "https://freebuff.com.evil.test/login",
        "https://freebuff.com./login",
        "https://www.freebuff.com/login",
        "https://user:secret@freebuff.com/login",
        "https://freebuff.com/login#fragment",
        "https://freebuff.com/login#",
        "https://codebuff.com/login",
    ] {
        assert!(!allowed(&Url::parse(value).unwrap()), "{value}");
    }
    let long = format!("https://freebuff.com/login?code={}", "x".repeat(8192));
    assert!(!allowed(&Url::parse(&long).unwrap()));
    let url = Url::parse("https://freebuff.com/login?code=synthetic&next=approve").unwrap();
    assert_eq!(
        browser_command(&url).get_args().last().unwrap(),
        url.as_str()
    );
}

#[test]
fn passes_the_url_as_one_argument_without_a_shell() {
    let url = Url::parse(AUTHORIZATION).unwrap();
    let command = browser_command(&url);
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args.last().unwrap(), &url.as_str());
    #[cfg(target_os = "windows")]
    {
        assert_eq!(command.get_program(), "rundll32.exe");
        assert_eq!(args.len(), 2);
        assert_eq!(args[0], "url.dll,FileProtocolHandler");
    }
    #[cfg(not(target_os = "windows"))]
    assert_eq!(args.len(), 1);
}

#[cfg(target_os = "windows")]
fn child(script: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("powershell.exe");
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    command.creation_flags(0x08000000);
    command
}

#[cfg(target_os = "windows")]
#[test]
fn waits_for_success_and_reports_process_failure() {
    let stopping = AtomicBool::new(false);
    assert!(run_bounded(
        child("exit 0"),
        Duration::from_secs(5),
        &stopping
    ));
    assert!(!run_bounded(
        child("exit 7"),
        Duration::from_secs(5),
        &stopping
    ));
}

#[cfg(target_os = "windows")]
#[test]
fn kills_and_reaps_its_child_at_the_deadline() {
    let started = Instant::now();
    assert!(!run_bounded(
        child("Start-Sleep -Seconds 30"),
        Duration::from_millis(100),
        &AtomicBool::new(false)
    ));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[cfg(target_os = "windows")]
#[test]
fn application_exit_cancels_a_live_launcher() {
    let browser = AuthorizationBrowser::default();
    assert!(browser.spawn(|stopping| {
        assert!(!run_bounded(
            child("Start-Sleep -Seconds 30"),
            Duration::from_secs(10),
            &stopping
        ));
    }));
    std::thread::sleep(Duration::from_millis(200));
    let started = Instant::now();
    browser.stop();
    assert!(started.elapsed() < Duration::from_secs(5));
}
