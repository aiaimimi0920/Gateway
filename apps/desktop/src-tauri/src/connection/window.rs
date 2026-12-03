use super::ConnectionState;
use std::io::Read;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::{
    webview::PageLoadEvent, window::Color, AppHandle, Manager, Url, WebviewUrl,
    WebviewWindowBuilder,
};

pub fn wait_for_console(url: &Url, local: bool) -> Result<(), String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(3))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| error.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(if local { 45 } else { 3 });
    loop {
        if let Ok(response) = client.get(url.clone()).send() {
            if response.status().is_success() {
                let mut body = String::new();
                if response.take(256 * 1024).read_to_string(&mut body).is_ok()
                    && body.contains("Neuro Gateway")
                    && body.contains("root")
                {
                    return Ok(());
                }
            }
        }
        if Instant::now() >= deadline {
            return Err(
                "Gateway /ui/ is unavailable. Check the server address and connection, then retry."
                    .into(),
            );
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

pub fn show_recovery(app: &AppHandle) {
    if super::idle_reaper::hidden(app) {
        return;
    }
    let category = super::idle_reaper::take_category(app);
    if let Some(window) = app.get_webview_window("main") {
        if let Some(category) = category {
            deliver_recovery_category(&window, &category);
        }
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(window) = super::idle_reaper::build_recovery_window(&handle, category.as_deref())
        {
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
}

fn console_settings_category(category: &str) -> Option<&'static str> {
    match category {
        "backend" | "network" => Some("network"),
        "desktop" | "appearance" => Some("appearance"),
        "about" => Some("about"),
        _ => None,
    }
}

pub(crate) fn console_is_ready(app: &AppHandle) -> bool {
    app.state::<ConnectionState>()
        .console_ready
        .load(Ordering::Acquire)
}

pub(crate) fn open_console_settings(app: &AppHandle, category: Option<&str>) -> bool {
    super::idle_reaper::cancel(app);
    if !app
        .state::<ConnectionState>()
        .console_ready
        .load(Ordering::Acquire)
    {
        return false;
    }
    let (Some(window), Some(webview)) = (
        app.get_window("gateway-console"),
        app.get_webview("gateway-console"),
    ) else {
        return false;
    };
    if window.show().is_err() {
        return false;
    }
    let _ = window.unminimize();
    let _ = window.set_focus();
    if let Some(settings) = app.get_webview_window("main") {
        let _ = settings.hide();
    }
    let detail = category
        .and_then(console_settings_category)
        .map_or_else(|| "null".to_string(), |name| format!("{name:?}"));
    webview.eval(format!(
        "window.__gatewayPendingSettings={detail};window.dispatchEvent(new CustomEvent('gateway:open-settings',{{detail:{detail}}}))"
    )).is_ok()
}

pub fn show_settings(app: &AppHandle) {
    show_category(app, "");
}

pub fn show_category(app: &AppHandle, category: &str) {
    if open_console_settings(app, Some(category)) {
        return;
    }
    // The caller uses a fixed allowlist; no server input is evaluated or passed to IPC.
    if let Some(window) = app.get_webview_window("main") {
        deliver_recovery_category(&window, category);
        show_recovery(app);
    } else if app.get_window("gateway-console").is_some() && !console_is_ready(app) {
        super::idle_reaper::queue_category(app, category);
    } else {
        super::idle_reaper::reopen_from_tray(app.clone(), Some(category.to_string()));
    }
}

pub(super) fn deliver_recovery_category(window: &tauri::WebviewWindow, category: &str) {
    let category = serde_json::json!(category);
    let _ = window.eval(format!("window.__gatewayRecoveryCategory={category};window.dispatchEvent(new Event('gateway-settings-category'))"));
}

fn is_current_console(current: &Url, requested: &Url) -> bool {
    current.origin() == requested.origin() && current.path().starts_with(requested.path())
}

pub fn open(app: &AppHandle, url: Url) -> Result<(), String> {
    *app.state::<ConnectionState>()
        .origin
        .lock()
        .map_err(|_| "Connection lock poisoned")? = Some(url.origin().ascii_serialization());
    if let Some(window) = app.get_window("gateway-console") {
        let webview = app
            .get_webview("gateway-console")
            .ok_or("Console webview unavailable")?;
        // Reopening the connected console must not unload its route draft or embedded settings panel.
        // Visibility also changes when minimizing to tray. A ready hidden
        // document is reusable; an unfinished or failed load must be retried.
        if app
            .state::<ConnectionState>()
            .console_ready
            .load(Ordering::Acquire)
            && webview
                .url()
                .is_ok_and(|current| is_current_console(&current, &url))
        {
            if !super::idle_reaper::hidden(app) {
                window.show().map_err(|error| error.to_string())?;
                window.unminimize().map_err(|error| error.to_string())?;
                let _ = window.set_focus();
            }
            if let Some(settings) = app.get_webview_window("main") {
                let _ = settings.hide();
                let _ = settings.destroy();
            }
            return Ok(());
        }
        super::panel::enqueue(app, super::panel::Request::Close);
        window
            .set_decorations(true)
            .map_err(|error| error.to_string())?;
        window
            .set_menu(native_menu(app)?)
            .map_err(|error| error.to_string())?;
        window.hide().map_err(|error| error.to_string())?;
        app.state::<ConnectionState>()
            .console_ready
            .store(false, Ordering::Release);
        webview.navigate(url).map_err(|error| error.to_string())?;
    } else {
        super::panel::enqueue(app, super::panel::Request::Close);
        let menu = native_menu(app)?;
        let navigation_app = app.clone();
        let browser_app = app.clone();
        // Server pages receive no native IPC permissions. Window chrome uses only
        // the fixed, intercepted navigation actions in chrome.rs.
        let builder = WebviewWindowBuilder::new(app, "gateway-console", WebviewUrl::External(url))
            .data_directory(crate::paths::gateway_app_dir()?.join("webview"))
            .use_https_scheme(true)
            .title("Gateway")
            .visible(false)
            .background_color(Color(6, 8, 13, 255))
            .inner_size(1280.0, 850.0)
            .min_inner_size(900.0, 600.0)
            .initialization_script(super::chrome::initialization_script())
            .on_page_load(|window, payload| {
                // Do not expose WebView2's empty document or the intermediate connection form.
                if !matches!(payload.event(), PageLoadEvent::Finished) {
                    window
                        .app_handle()
                        .state::<ConnectionState>()
                        .console_ready
                        .store(false, Ordering::Release);
                    return;
                }
                let app = window.app_handle();
                let allowed = app
                    .state::<ConnectionState>()
                    .origin
                    .lock()
                    .map(|origin| {
                        origin.as_ref() == Some(&payload.url().origin().ascii_serialization())
                    })
                    .unwrap_or(false);
                if !allowed {
                    show_recovery(app);
                    return;
                }
                app.state::<ConnectionState>()
                    .console_ready
                    .store(true, Ordering::Release);
                if super::idle_reaper::hidden(app) {
                    return;
                }
                if !window.is_visible().unwrap_or(false) {
                    if window.show().is_err() {
                        app.state::<ConnectionState>()
                            .console_ready
                            .store(false, Ordering::Release);
                        show_recovery(app);
                        return;
                    }
                    let _ = window.set_focus();
                }
                if let Some(settings) = app.get_webview_window("main") {
                    let _ = settings.destroy();
                }
                super::idle_reaper::on_console_ready(app);
            })
            .menu(menu)
            .on_new_window(move |url, _| {
                browser_app
                    .state::<super::authorization_browser::AuthorizationBrowser>()
                    .open(browser_app.clone(), url);
                // OAuth uses the system browser, never an IPC-enabled child WebView.
                tauri::webview::NewWindowResponse::Deny
            })
            .on_navigation(move |target| {
                if super::chrome::handle_navigation(&navigation_app, "gateway-console", target) {
                    return false;
                }
                // A full document navigation bypasses React's unmount cleanup.
                super::panel::enqueue(&navigation_app, super::panel::Request::Close);
                navigation_app
                    .state::<ConnectionState>()
                    .origin
                    .lock()
                    .map(|allowed| allowed.as_ref() == Some(&target.origin().ascii_serialization()))
                    .unwrap_or(false)
            })
            .on_menu_event(|window, event| match event.id().as_ref() {
                "gateway-connection" => show_category(window.app_handle(), "backend"),
                "gateway-quit" => window.app_handle().exit(0),
                _ => {}
            });
        #[cfg(windows)]
        let builder = builder.additional_browser_args(crate::paths::WEBVIEW_BROWSER_ARGS);
        builder.build().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_the_same_console_keeps_its_current_document() {
        let target = Url::parse("http://127.0.0.1:4200/ui/").unwrap();
        for (address, expected) in [
            ("http://127.0.0.1:4200/ui/", true),
            ("http://127.0.0.1:4200/ui/providers?kilo=1#pool", true),
            ("http://127.0.0.1:4200/ui-other", false),
            ("http://127.0.0.1:4400/ui/", false),
        ] {
            assert_eq!(
                is_current_console(&Url::parse(address).unwrap(), &target),
                expected
            );
        }
    }

    #[test]
    fn maps_native_categories_to_console_settings_tabs() {
        assert_eq!(console_settings_category("backend"), Some("network"));
        assert_eq!(console_settings_category("desktop"), Some("appearance"));
        assert_eq!(console_settings_category("about"), Some("about"));
        assert_eq!(console_settings_category("diagnostics"), None);
    }
}

fn native_menu(app: &AppHandle) -> Result<Menu<tauri::Wry>, String> {
    let settings = MenuItem::with_id(
        app,
        "gateway-connection",
        "连接设置 / Connection",
        true,
        Some("CmdOrCtrl+Shift+G"),
    )
    .map_err(|error| error.to_string())?;
    let quit = MenuItem::with_id(
        app,
        "gateway-quit",
        "退出 / Quit",
        true,
        Some("CmdOrCtrl+Q"),
    )
    .map_err(|error| error.to_string())?;
    Menu::with_items(app, &[&settings, &quit]).map_err(|error| error.to_string())
}
