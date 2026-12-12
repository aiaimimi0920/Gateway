mod autostart;
mod connection;
mod desktop_settings;
mod desktop_tray;
mod logs;
mod paths;
mod process;
mod profile;
mod sleep_prevention;
mod startup_arguments;
mod state;
mod tray_popup;
mod updates;

use serde::Serialize;
use state::GatewayDesktopState;

use crate::logs::{open_gateway_log_directory, read_gateway_log_tail};
use crate::process::{get_gateway_process_snapshot, start_gateway_sidecar, stop_gateway_sidecar};
use crate::profile::{
    check_gateway_profile_paths, delete_profile, list_profiles, load_profile, save_profile,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayUiRuntimeInfo {
    pub app_name: String,
    pub theme_family: String,
    pub gateway_mode: String,
}

#[tauri::command]
fn get_gateway_ui_runtime_info() -> GatewayUiRuntimeInfo {
    GatewayUiRuntimeInfo {
        app_name: "Gateway UI".to_string(),
        theme_family: "NeuroTerminal".to_string(),
        gateway_mode: "headless-first".to_string(),
    }
}

pub fn run() {
    if let Err(error) = startup_arguments::apply() {
        eprintln!("Gateway startup failed: {error}");
        std::process::exit(1);
    }
    match updates::install::redirect() {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => {
            eprintln!("Gateway update startup failed: {error}");
        }
    }
    process::capture_local_deployment();
    match connection::headless::run_if_disabled() {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => {
            eprintln!("Gateway startup failed: {error}");
            std::process::exit(1);
        }
    }
    tauri::Builder::default()
        .register_uri_scheme_protocol("gateway-settings", connection::presentation::handle)
        .manage(GatewayDesktopState::default())
        .manage(updates::Updates::default())
        .manage(connection::ConnectionState::default())
        .manage(connection::idle_reaper::IdleReaper::default())
        .manage(connection::panel::PanelState::default())
        .manage(desktop_settings::SettingsState::default())
        .manage(sleep_prevention::SleepPrevention::default())
        .manage(connection::authorization_browser::AuthorizationBrowser::default())
        .setup(|app| {
            let data = paths::gateway_app_dir().map_err(std::io::Error::other)?;
            use tauri::Manager;
            *app.state::<desktop_settings::SettingsState>()
                .0
                .lock()
                .map_err(|_| std::io::Error::other("Settings lock poisoned"))? =
                desktop_settings::load(&data.join("desktop-settings.json"))
                    .map_err(std::io::Error::other)?;
            let sleep_mode = app
                .state::<desktop_settings::SettingsState>()
                .0
                .lock()
                .map_err(|_| std::io::Error::other("Settings lock poisoned"))?
                .sleep_mode;
            app.state::<sleep_prevention::SleepPrevention>()
                .apply(sleep_mode)
                .map_err(std::io::Error::other)?;
            let chrome_app = app.handle().clone();
            let builder =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                    .data_directory(data.join("webview"))
                    .initialization_script(connection::chrome::initialization_script())
                    .on_navigation(move |url| {
                        !connection::chrome::handle_navigation(&chrome_app, "main", url)
                    });
            #[cfg(windows)]
            let builder = builder.additional_browser_args(paths::WEBVIEW_BROWSER_ARGS);
            builder.build()?;
            if let Err(error) = desktop_tray::setup(app.handle()) {
                eprintln!("Gateway tray unavailable: {error}");
            }
            updates::handoff::watch(app.handle(), &data).map_err(std::io::Error::other)?;
            connection::acknowledge_external_update().map_err(std::io::Error::other)?;
            updates::start(app.handle());
            Ok(())
        })
        .on_window_event(connection::handle_window_event)
        .invoke_handler(|invoke| {
            if invoke.message.webview_ref().label() == tray_popup::LABEL {
                let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
                    tray_popup::tray_action,
                    tray_popup::tray_appearance,
                    tray_popup::tray_startup
                ];
                return handler(invoke);
            }
            // Embedded assets receive only settings commands, not legacy profile/process/log-tail IPC.
            if invoke.message.webview_ref().label() == connection::panel::LABEL {
                let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
                    connection::load_gateway_connection,
                    connection::connect_gateway,
                    connection::test_gateway_connection,
                    desktop_settings::load_gateway_desktop_preferences,
                    desktop_settings::save_gateway_desktop_preferences,
                    updates::gateway_about_action,
                    connection::panel::set_gateway_settings_busy,
                    connection::panel::set_gateway_settings_height,
                    connection::panel::gateway_settings_ready,
                ];
                return handler(invoke);
            }
            // Server content must never reach application commands, including legacy commands.
            if invoke.message.webview_ref().label() != "main" {
                invoke
                    .resolver
                    .reject("Native commands are restricted to connection settings");
                return true;
            }
            let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
                connection::load_gateway_connection,
                connection::connect_gateway,
                connection::test_gateway_connection,
                desktop_settings::load_gateway_desktop_preferences,
                desktop_settings::save_gateway_desktop_preferences,
                updates::gateway_about_action,
                get_gateway_ui_runtime_info,
                list_profiles,
                load_profile,
                save_profile,
                delete_profile,
                check_gateway_profile_paths,
                start_gateway_sidecar,
                stop_gateway_sidecar,
                get_gateway_process_snapshot,
                open_gateway_log_directory,
                read_gateway_log_tail,
            ];
            handler(invoke)
        })
        .build(tauri::generate_context!())
        .expect("error while building Gateway UI desktop")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested { api, code, .. } => {
                if code.is_none() && connection::idle_reaper::should_prevent_implicit_exit(app) {
                    api.prevent_exit();
                }
            }
            tauri::RunEvent::Exit => {
                updates::stop(app);
                use tauri::Manager;
                app.state::<sleep_prevention::SleepPrevention>().stop();
                app.state::<connection::authorization_browser::AuthorizationBrowser>()
                    .stop();
                let _ = stop_gateway_sidecar(app.state::<GatewayDesktopState>());
            }
            _ => {}
        });
}
