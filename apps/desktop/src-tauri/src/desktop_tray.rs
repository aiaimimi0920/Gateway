use tauri::{
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

pub fn restore(app: &AppHandle) {
    crate::connection::idle_reaper::cancel(app);
    let window = app
        .get_window("gateway-console")
        .filter(|_| crate::connection::window::console_is_ready(app))
        .or_else(|| app.get_window("main"));
    if let Some(window) = window {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    } else {
        crate::connection::idle_reaper::reopen_from_tray(app.clone(), None);
    }
}
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id("gateway-tray")
        .tooltip("Neuro Gateway")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                match button {
                    MouseButton::Left => restore(tray.app_handle()),
                    MouseButton::Right => {
                        let app = tray.app_handle().clone();
                        // WebView2 window creation must not block its own event handler.
                        tauri::async_runtime::spawn_blocking(move || {
                            static OPENING: std::sync::Mutex<()> = std::sync::Mutex::new(());
                            if let Ok(_guard) = OPENING.try_lock() {
                                if let Err(error) = crate::tray_popup::show(&app, position) {
                                    eprintln!("Gateway tray popup unavailable: {error}");
                                }
                            }
                        });
                    }
                    _ => {}
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
