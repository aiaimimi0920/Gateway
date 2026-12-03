//! Bounded 60-second tray idle WebView release and on-demand window restoration.
//!
//! Keeps instant (<60s) restore semantics and releases WebViews after sustained
//! background idle. The OS controls Chromium process reclamation.
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, Url, WebviewWindow};

pub const IDLE_RELEASE_DELAY: Duration = Duration::from_secs(60);

#[derive(Debug)]
struct Inner {
    generation: u64,
    hidden_in_tray: bool,
    reopening: bool,
    appearance: (bool, bool),
    pending_locale: Option<&'static str>,
    pending_category: Option<String>,
    timer: Option<std::sync::mpsc::Sender<()>>,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            generation: 0,
            hidden_in_tray: false,
            reopening: false,
            appearance: (false, false),
            pending_locale: None,
            pending_category: None,
            timer: None,
        }
    }
}

impl Inner {
    fn arm_hide(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.hidden_in_tray = true;
        self.generation
    }

    fn cancel(&mut self) {
        self.timer.take();
        self.generation = self.generation.wrapping_add(1);
        self.hidden_in_tray = false;
    }

    fn can_reap(&self, expected_generation: u64) -> bool {
        self.hidden_in_tray && !self.reopening && self.generation == expected_generation
    }
}

#[derive(Default)]
pub struct IdleReaper(Mutex<Inner>, Mutex<()>);

fn with_inner<R>(app: &AppHandle, f: impl FnOnce(&mut Inner) -> R) -> Option<R> {
    let state = app.state::<IdleReaper>();
    let result = match state.0.lock() {
        Ok(mut inner) => Some(f(&mut inner)),
        Err(_) => None,
    };
    result
}

pub fn local_app_url(app: &AppHandle) -> Url {
    if tauri::is_dev() {
        if let Some(url) = &app.config().build.dev_url {
            return url.clone();
        }
    }
    // Same default WebviewUrl::App scheme as the child builder (use_https_scheme=false).
    Url::parse(if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    })
    .expect("static local asset URL")
}

pub fn cached_appearance(app: &AppHandle) -> (bool, bool) {
    with_inner(app, |inner| inner.appearance).unwrap_or((false, false))
}

pub fn update_cached_appearance(app: &AppHandle, appearance: (bool, bool)) {
    with_inner(app, |inner| inner.appearance = appearance);
}

pub fn set_pending_locale(app: &AppHandle, english: bool) {
    with_inner(app, |inner| {
        inner.appearance.0 = english;
        inner.pending_locale = Some(if english { "en-US" } else { "zh-CN" });
    });
}

pub fn clear_pending_locale(app: &AppHandle) {
    with_inner(app, |inner| inner.pending_locale = None);
}

pub fn cancel(app: &AppHandle) {
    with_inner(app, Inner::cancel);
}

pub fn should_prevent_implicit_exit(app: &AppHandle) -> bool {
    crate::desktop_settings::minimize_to_tray(app)
}

pub fn hidden(app: &AppHandle) -> bool {
    with_inner(app, |inner| inner.hidden_in_tray).unwrap_or(false)
}

pub fn on_console_ready(app: &AppHandle) {
    let Some((locale, category)) = with_inner(app, |inner| {
        inner.cancel();
        (inner.pending_locale.take(), inner.pending_category.take())
    }) else {
        return;
    };
    if let Some(locale) = locale {
        if let Some(view) = app.get_webview("gateway-console") {
            let _ = view.eval(locale_script(locale));
        }
    }
    if let Some(category) = category {
        let category_arg = if category.is_empty() {
            None
        } else {
            Some(category.as_str())
        };
        let _ = super::window::open_console_settings(app, category_arg);
    }
    refresh_appearance_async(app);
}

pub fn queue_category(app: &AppHandle, category: &str) {
    with_inner(app, |inner| {
        inner.pending_category = Some(category.to_owned())
    });
}

pub fn take_category(app: &AppHandle) -> Option<String> {
    with_inner(app, |inner| inner.pending_category.take()).flatten()
}

pub fn refresh_appearance_async(app: &AppHandle) {
    let Some(view) = app
        .get_webview("gateway-console")
        .or_else(|| app.get_webview("main"))
    else {
        return;
    };
    let handle = app.clone();
    let _ = view.eval_with_callback(
        "[document.documentElement.lang === 'en-US', document.documentElement.dataset.ntTheme === 'light']",
        move |raw| {
            if let Ok(parsed) = serde_json::from_str::<(bool, bool)>(&raw) {
                update_cached_appearance(&handle, parsed);
            }
        },
    );
}

pub fn schedule_tray_hide(app: &AppHandle) {
    refresh_appearance_async(app);
    let (tx, rx) = std::sync::mpsc::channel();
    let expected_generation = {
        let state = app.state::<IdleReaper>();
        let Ok(mut inner) = state.0.lock() else {
            return;
        };
        inner.timer = Some(tx);
        inner.arm_hide()
    };
    let handle = app.clone();
    std::thread::spawn(move || {
        if matches!(
            rx.recv_timeout(IDLE_RELEASE_DELAY),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ) {
            reap_if_still_idle(&handle, expected_generation);
        }
    });
}

fn reap_if_still_idle(app: &AppHandle, expected_generation: u64) {
    if !crate::desktop_settings::minimize_to_tray(app) {
        return;
    }
    let main_app = app.clone();
    let _ = app.run_on_main_thread(move || {
        if !with_inner(&main_app, |inner| {
            inner.generation == expected_generation && inner.hidden_in_tray
        })
        .unwrap_or(false)
        {
            return;
        }
        if with_inner(&main_app, |inner| inner.reopening).unwrap_or(false) {
            schedule_tray_hide(&main_app);
            return;
        }
        let any_visible = ["gateway-console", "main"].into_iter().any(|label| {
            main_app
                .get_window(label)
                .is_some_and(|w| w.is_visible().unwrap_or(true))
        });
        if any_visible {
            cancel(&main_app);
            return;
        }
        let connection = main_app.state::<super::ConnectionState>();
        let Ok(_busy) = connection.busy.try_lock() else {
            schedule_tray_hide(&main_app);
            return;
        };
        {
            let state = main_app.state::<IdleReaper>();
            let Ok(inner) = state.0.lock() else {
                return;
            };
            if !inner.can_reap(expected_generation) {
                return;
            }
        }
        super::panel::enqueue(&main_app, super::panel::Request::Close);
        main_app
            .state::<super::ConnectionState>()
            .console_ready
            .store(false, std::sync::atomic::Ordering::Release);
        for label in ["gateway-console", "main", crate::tray_popup::LABEL] {
            if let Some(window) = main_app.get_window(label) {
                if let Err(error) = window.destroy() {
                    eprintln!("Gateway idle window release failed ({label}): {error}");
                    schedule_tray_hide(&main_app);
                }
            }
        }
    });
}

pub fn locale_script(locale: &str) -> String {
    // Called with one of two native-owned constants. Also seed a not-yet-mounted document.
    format!("localStorage.setItem('gateway-ui-locale','{locale}');window.dispatchEvent(new CustomEvent('gateway:tray-locale',{{detail:'{locale}'}}))")
}

pub fn build_recovery_window(
    app: &AppHandle,
    category: Option<&str>,
) -> Result<WebviewWindow, String> {
    // Builders synchronize with the UI thread; serialize only the blocking callers,
    // never hold the lifecycle lock across native window creation.
    let state = app.state::<IdleReaper>();
    let _build = state
        .1
        .lock()
        .map_err(|_| "Recovery builder lock poisoned")?;
    if let Some(existing) = app.get_webview_window("main") {
        if let Some(category) = category {
            super::window::deliver_recovery_category(&existing, category);
        }
        return Ok(existing);
    }
    let data = crate::paths::gateway_app_dir()?;
    let chrome_app = app.clone();
    let builder = tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])
        .map_err(|error| error.to_string())?
        .data_directory(data.join("webview"))
        .initialization_script(super::chrome::initialization_script())
        .initialization_script("window.__GATEWAY_RECOVERY__ = true")
        .initialization_script(format!(
            "window.__gatewayRecoveryCategory={}",
            serde_json::json!(category)
        ))
        .initialization_script(
            with_inner(app, |inner| inner.pending_locale.map(locale_script))
                .flatten()
                .unwrap_or_default(),
        )
        .on_navigation(move |url| !super::chrome::handle_navigation(&chrome_app, "main", url));
    #[cfg(windows)]
    let builder = builder.additional_browser_args(crate::paths::WEBVIEW_BROWSER_ARGS);
    let window = builder.build().map_err(|error| error.to_string())?;
    Ok(window)
}

pub fn reopen_from_tray(app: AppHandle, category: Option<String>) {
    {
        let state = app.state::<IdleReaper>();
        let Ok(mut inner) = state.0.lock() else {
            return;
        };
        if inner.reopening {
            if category.is_some() {
                inner.pending_category = category;
            }
            return;
        }
        inner.cancel();
        inner.reopening = true;
        inner.pending_category = category;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let result = super::reconnect_saved(&app);
        let fallback_category = {
            let state = app.state::<IdleReaper>();
            let category = if let Ok(mut inner) = state.0.lock() {
                inner.reopening = false;
                if result.is_err() {
                    inner.pending_category.take()
                } else {
                    None
                }
            } else {
                None
            };
            category
        };
        if result.is_err() && !hidden(&app) {
            if let Ok(recovery) = build_recovery_window(&app, fallback_category.as_deref()) {
                let _ = recovery.show();
                let _ = recovery.set_focus();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::Inner;

    #[test]
    fn arm_and_cancel_invalidate_older_idle_generations() {
        let mut inner = Inner::default();
        let gen1 = inner.arm_hide();
        let (sender, receiver) = std::sync::mpsc::channel();
        inner.timer = Some(sender);
        assert!(inner.can_reap(gen1));
        inner.cancel();
        assert_eq!(
            receiver.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Disconnected)
        );
        assert!(!inner.can_reap(gen1));
        let gen2 = inner.arm_hide();
        assert_ne!(gen1, gen2);
        assert!(inner.can_reap(gen2));
        inner.reopening = true;
        assert!(!inner.can_reap(gen2));
    }
}
