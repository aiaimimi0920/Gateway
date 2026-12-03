//! A local-only, frameless Neuro menu; the connected server never receives its IPC.
use tauri::{AppHandle, Manager};
#[cfg(not(windows))]
use tauri::{PhysicalPosition, WebviewUrl, WebviewWindowBuilder};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::show;

pub const LABEL: &str = "gateway-tray-popup";
#[cfg(any(not(windows), test))]
fn anchor(point: i32, origin: i32, available: u32, length: i32) -> i32 {
    let end = origin.saturating_add_unsigned(available);
    let start = if point.saturating_add(length) > end {
        point.saturating_sub(length)
    } else {
        point
    };
    start.clamp(origin, end.saturating_sub(length).max(origin))
}

#[cfg(not(windows))]
pub fn show(app: &AppHandle, point: PhysicalPosition<f64>) -> Result<(), String> {
    const WIDTH: f64 = 204.;
    const HEIGHT: f64 = 196.;
    let monitor = app
        .monitor_from_point(point.x, point.y)
        .map_err(|e| e.to_string())?
        .ok_or("Cannot locate tray monitor")?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let pos = PhysicalPosition::new(
        anchor(
            point.x as i32,
            area.position.x,
            area.size.width,
            (WIDTH * scale).ceil() as i32,
        ),
        anchor(
            point.y as i32,
            area.position.y,
            area.size.height,
            (HEIGHT * scale).ceil() as i32,
        ),
    );
    let win = match app.get_webview_window(LABEL) {
        Some(win) => win,
        None => WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
            .initialization_script("window.__GATEWAY_TRAY__ = true")
            .data_directory(crate::paths::gateway_app_dir()?.join("webview"))
            .visible(false)
            .focused(false)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .inner_size(WIDTH, HEIGHT)
            .background_color(tauri::window::Color(14, 18, 24, 255))
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .build()
            .map_err(|e| e.to_string())?,
    };
    win.set_position(pos)
        .and_then(|_| win.show())
        .and_then(|_| win.set_focus())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn tray_appearance(app: AppHandle) -> Result<(bool, bool), String> {
    let Some(view) = app
        .get_webview("gateway-console")
        .or_else(|| app.get_webview("main"))
    else {
        return Ok(crate::connection::idle_reaper::cached_appearance(&app));
    };
    // Import two presentation bits only. Never interpolate server-controlled text into the menu.
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    if view
        .eval_with_callback(
            "[document.documentElement.lang === 'en-US', document.documentElement.dataset.ntTheme === 'light']",
            move |s| {
                let _ = tx.try_send(s);
            },
        )
        .is_err()
    {
        return Ok(crate::connection::idle_reaper::cached_appearance(&app));
    }
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match rx.recv_timeout(std::time::Duration::from_secs(2)) {
            Ok(json) => {
                let parsed: (bool, bool) =
                    serde_json::from_str(&json).map_err(|e| e.to_string())?;
                crate::connection::idle_reaper::update_cached_appearance(&handle, parsed);
                Ok(parsed)
            }
            Err(_) => Ok(crate::connection::idle_reaper::cached_appearance(&handle)),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn tray_startup(app: AppHandle, enabled: Option<bool>) -> Result<Option<bool>, String> {
    if !cfg!(windows) {
        return Ok(None);
    }
    let state = app.state::<crate::desktop_settings::SettingsState>();
    let _guard = state.0.lock().map_err(|_| "Settings lock poisoned")?;
    if let Some(value) = enabled {
        crate::autostart::set(value)?;
        for label in ["main", crate::connection::panel::LABEL] {
            if let Some(view) = app.get_webview(label) {
                let _ = view.eval(format!(
                    "window.dispatchEvent(new CustomEvent('gateway:autostart',{{detail:{value}}}))"
                ));
            }
        }
    }
    crate::autostart::enabled().map(Some)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Open,
    Settings,
    Exit,
    English,
    Chinese,
    Dismiss,
}

#[tauri::command]
pub fn tray_action(app: AppHandle, action: Action) -> Result<(), String> {
    if let Some(win) = app.get_window(LABEL) {
        win.hide().map_err(|e| e.to_string())?;
    }
    match action {
        Action::Open | Action::Settings => {
            // Serialize Win32 popup actions with idle destruction on the event loop.
            let handle = app.clone();
            app.run_on_main_thread(move || {
                if matches!(action, Action::Open) {
                    crate::desktop_tray::restore(&handle)
                } else {
                    crate::connection::window::show_settings(&handle)
                }
            })
            .map_err(|error| error.to_string())?;
        }
        Action::Exit => app.exit(0),
        Action::Dismiss => (),
        Action::English | Action::Chinese => {
            let english = matches!(action, Action::English);
            let locale = if english { "en-US" } else { "zh-CN" };
            crate::connection::idle_reaper::set_pending_locale(&app, english);
            for label in ["main", "gateway-console", crate::connection::panel::LABEL] {
                if let Some(view) = app.get_webview(label) {
                    view.eval(crate::connection::idle_reaper::locale_script(locale))
                        .map_err(|e| e.to_string())?;
                    if label == "gateway-console" {
                        crate::connection::idle_reaper::clear_pending_locale(&app);
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clamps_to_work_area_on_either_side_of_primary_monitor() {
        assert_eq!(anchor(-12, -1920, 1920, 204), -216);
        assert_eq!(anchor(1050, 0, 1040, 196), 844);
        assert_eq!(anchor(-18, 0, 1024, 204), 0);
    }
}
