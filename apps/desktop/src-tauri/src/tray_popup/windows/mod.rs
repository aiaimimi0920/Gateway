//! Neuro mini-menu rendering and cascade geometry follow Loom (docs/licenses/loom-tray-MIT.txt).
//! Unlike Loom's active modal loop, the Explorer flyout keeps the foreground.
mod geometry;
mod model;
mod session;
#[cfg(test)]
mod tests;
mod win32_paint;
mod win32_window;

use super::{tray_action, tray_appearance, tray_startup, Action};
use model::{menu, TrayAction};
use tauri::{AppHandle, PhysicalPosition};
use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetForegroundWindow};

pub fn show(app: &AppHandle, point: PhysicalPosition<f64>) -> Result<(), String> {
    // Called off the Tauri event loop; do not activate any window to query state.
    let foreground = unsafe { GetForegroundWindow() };
    let (english, light) = match tauri::async_runtime::block_on(tray_appearance(app.clone())) {
        Ok(appearance) => appearance,
        Err(e) => {
            // Opening/quit must still work when the console itself is unavailable.
            eprintln!("Gateway tray locale unavailable: {e}");
            super::super::connection::idle_reaper::cached_appearance(app)
        }
    };
    let startup = tray_startup(app.clone(), None).unwrap_or_else(|e| {
        eprintln!("Gateway tray autostart unavailable: {e}");
        None
    });
    let monitor = app
        .monitor_from_point(point.x, point.y)
        .map_err(|e| e.to_string())?
        .ok_or("Cannot locate tray monitor")?;
    if unsafe { GetForegroundWindow() } != foreground {
        return Ok(());
    }
    let action = session::track(
        menu(english, startup),
        POINT {
            x: point.x as i32,
            y: point.y as i32,
        },
        (monitor.scale_factor() * 96.).round() as u32,
        foreground,
        light,
    )?;
    let action = match action {
        None => return Ok(()),
        Some(TrayAction::Autostart(value)) => {
            return tray_startup(app.clone(), Some(value)).map(|_| ())
        }
        Some(TrayAction::Open) => Action::Open,
        Some(TrayAction::Settings) => Action::Settings,
        Some(TrayAction::Exit) => Action::Exit,
        Some(TrayAction::Language(true)) => Action::English,
        Some(TrayAction::Language(false)) => Action::Chinese,
    };
    tray_action(app.clone(), action)
}
