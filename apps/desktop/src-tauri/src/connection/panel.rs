//! A local, capability-scoped child webview inside the console's existing native window.
use super::panel_request::Layout;
use std::sync::Mutex;
use tauri::{
    webview::PageLoadEvent, window::Color, AppHandle, Manager, Webview, WebviewBuilder, WebviewUrl,
};

pub const LABEL: &str = "gateway-local-settings";
pub enum Request {
    Show(Layout),
    Hide,
    ReapHidden(u64),
    Close,
}
#[derive(Default)]
struct Queue {
    pending: Option<Request>,
    close_pending: bool,
    running: bool,
    active: Option<Layout>,
    visible: bool,
    revision: u64,
    ready: Option<u64>,
    hide_seq: u64,
}
impl Queue {
    fn push(&mut self, request: Request) {
        match request {
            Request::Close => {
                self.close_pending = true;
                self.pending = None;
            }
            Request::ReapHidden(seq) => {
                // Never overwrite an incoming Show/Hide or a pending Close barrier.
                if !self.visible && self.hide_seq == seq && self.pending.is_none() {
                    self.pending = Some(Request::ReapHidden(seq));
                }
            }
            other => {
                self.pending = Some(other);
            }
        }
    }
    fn take(&mut self) -> Option<Request> {
        if self.close_pending {
            self.close_pending = false;
            Some(Request::Close)
        } else {
            self.pending.take()
        }
    }
    fn should_reap(&self, seq: u64) -> bool {
        !self.visible && self.hide_seq == seq && self.pending.is_none() && !self.close_pending
    }
    fn may_reveal(&self, revision: u64) -> bool {
        self.visible
            && self.revision == revision
            && self.ready == Some(revision)
            && self.pending.is_none()
            && !self.close_pending
    }
}
#[derive(Default)]
pub struct PanelState(Mutex<Queue>);

/// Coalesce resize/navigation bursts into one worker and one latest request, never an unbounded queue.
pub fn enqueue(app: &AppHandle, request: Request) {
    let state = app.state::<PanelState>();
    let Ok(mut queue) = state.0.lock() else {
        return;
    };
    queue.push(request);
    if queue.running {
        return;
    }
    queue.running = true;
    drop(queue);
    let app = app.clone();
    // add_child synchronizes with the UI thread; never call it from on_navigation directly.
    tauri::async_runtime::spawn_blocking(move || loop {
        let state = app.state::<PanelState>();
        let request = {
            let Ok(mut queue) = state.0.lock() else {
                return;
            };
            match queue.take() {
                Some(request) => request,
                None => {
                    queue.running = false;
                    return;
                }
            }
        };
        let result = match request {
            Request::Show(layout) => show(&app, layout),
            Request::Hide => hide(&app),
            Request::ReapHidden(seq) => reap_hidden(&app, seq),
            Request::Close => close(&app),
        };
        if result.is_err() {
            let _ = close(&app);
            notify(
                &app,
                "window.dispatchEvent(new Event('gateway:settings-error'))",
            );
        }
    });
}

fn notify(app: &AppHandle, script: &str) {
    if let Some(console) = app.get_webview("gateway-console") {
        let _ = console.eval(script);
    }
}

fn close(app: &AppHandle) -> Result<(), String> {
    hide_inner(app, false)?;
    if let Some(view) = app.get_webview(LABEL) {
        view.close().map_err(|error| error.to_string())?;
    }
    let state = app.state::<PanelState>();
    let mut queue = state.0.lock().map_err(|_| "Settings lock poisoned")?;
    queue.active = None;
    queue.ready = None;
    Ok(())
}

fn reap_hidden(app: &AppHandle, seq: u64) -> Result<(), String> {
    let should_close = app
        .state::<PanelState>()
        .0
        .lock()
        .map_err(|_| "Settings lock poisoned")?
        .should_reap(seq);
    if should_close {
        close(app)?;
    }
    Ok(())
}

const HIDE_REAP_DELAY_MS: u64 = 800;

fn hide(app: &AppHandle) -> Result<(), String> {
    hide_inner(app, true)
}

// Reap the hidden local view shortly after leaving settings so sub-tab switches stay
// instant while normal console browsing retains only the active console WebView2.
fn hide_inner(app: &AppHandle, schedule_reap: bool) -> Result<(), String> {
    let seq = {
        let state = app.state::<PanelState>();
        let mut queue = state.0.lock().map_err(|_| "Settings lock poisoned")?;
        queue.visible = false;
        queue.hide_seq = queue.hide_seq.wrapping_add(1);
        queue.hide_seq
    };
    if let Some(view) = app.get_webview(LABEL) {
        view.hide().map_err(|e| e.to_string())?;
        if schedule_reap {
            let handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(HIDE_REAP_DELAY_MS));
                enqueue(&handle, Request::ReapHidden(seq));
            });
        }
    }
    notify(
        app,
        "window.dispatchEvent(new CustomEvent('gateway:settings-busy',{detail:false}))",
    );
    Ok(())
}

fn show(app: &AppHandle, layout: Layout) -> Result<(), String> {
    let window = app
        .get_window("gateway-console")
        .ok_or("Console window unavailable")?;
    let viewport = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical(window.scale_factor().map_err(|e| e.to_string())?);
    let bounds = layout
        .bounds(viewport)
        .ok_or("Settings slot is outside the window")?;
    let (same, revision) = {
        let state = app.state::<PanelState>();
        let mut queue = state.0.lock().map_err(|_| "Settings lock poisoned")?;
        let same = queue
            .active
            .as_ref()
            .is_some_and(|active| active.same_content(&layout));
        if !same {
            queue.revision += 1;
            queue.ready = None;
        }
        queue.visible = true;
        queue.hide_seq = queue.hide_seq.wrapping_add(1);
        queue.active = Some(layout.clone());
        (same, queue.revision)
    };
    if let Some(view) = app.get_webview(LABEL) {
        if same {
            view.set_bounds(bounds).map_err(|e| e.to_string())?;
            reveal(app, revision)?;
        } else {
            // Hide before applying new bounds so switching sub-tabs never stretches the old bitmap.
            view.hide().map_err(|e| e.to_string())?;
            view.set_bounds(bounds).map_err(|e| e.to_string())?;
            update_context(app)?;
        }
        return Ok(());
    }
    let context = context(app, &layout, revision)?;
    let script = format!("Object.defineProperty(window,'__GATEWAY_EMBEDDED_SETTINGS__',{{value:Object.freeze({context})}});if(document.documentElement)document.documentElement.dataset.ntTheme={:?};", layout.theme);
    let trusted = super::idle_reaper::local_app_url(app);
    let builder = WebviewBuilder::new(LABEL, WebviewUrl::App("index.html".into()))
        .data_directory(crate::paths::gateway_app_dir()?.join("webview"))
        .initialization_script(script)
        .background_color(if layout.theme == "light" {
            Color(248, 250, 243, 255)
        } else {
            Color(9, 12, 17, 255)
        })
        // No remote document or popup can inherit this view's native capability.
        .on_navigation(move |url| {
            url.scheme() == trusted.scheme()
                && url.host() == trusted.host()
                && url.port() == trusted.port()
                && url.username().is_empty()
                && url.password().is_none()
                && matches!(url.path(), "/" | "/index.html")
                && url.query().is_none()
                && url.fragment().is_none()
        })
        .on_page_load(|view, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                // A category/resize request may have arrived before React installed its listener.
                let _ = update_context(view.app_handle());
            }
        })
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
    #[cfg(windows)]
    let builder = builder.additional_browser_args(crate::paths::WEBVIEW_BROWSER_ARGS);
    let view = window
        .add_child(builder, bounds.position, bounds.size)
        .map_err(|e| e.to_string())?;
    view.hide().map_err(|e| e.to_string())?;
    // Readiness can race add_child's return. Reconcile after the initial hide, too.
    reveal(app, revision)?;
    Ok(())
}

fn context(app: &AppHandle, layout: &Layout, revision: u64) -> Result<serde_json::Value, String> {
    let current = app
        .state::<super::ConnectionState>()
        .origin
        .lock()
        .map_err(|_| "Connection lock poisoned")?
        .clone()
        .unwrap_or_default();
    Ok(
        serde_json::json!({"category":layout.category,"theme":layout.theme,"locale":layout.locale,"current":current,"revision":revision}),
    )
}

fn update_context(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<PanelState>();
    let (layout, revision) = {
        let queue = state.0.lock().map_err(|_| "Settings lock poisoned")?;
        (queue.active.clone(), queue.revision)
    };
    if let (Some(layout), Some(view)) = (layout, app.get_webview(LABEL)) {
        let context = context(app, &layout, revision)?;
        view.eval(format!("window.dispatchEvent(new CustomEvent('gateway:settings-context',{{detail:{context}}}))"))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// Recheck desired state on the UI thread: stale React readiness must not reopen a hidden panel.
fn reveal(app: &AppHandle, revision: u64) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let state = handle.state::<PanelState>();
        let Ok(queue) = state.0.lock() else {
            return;
        };
        if queue.may_reveal(revision) {
            if let Some(view) = handle.get_webview(LABEL) {
                if view.show().is_ok() {
                    notify(
                        &handle,
                        "window.dispatchEvent(new Event('gateway:settings-ready'))",
                    );
                }
            }
        }
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn gateway_settings_ready(
    app: AppHandle,
    webview: Webview,
    revision: u64,
) -> Result<(), String> {
    if webview.label() != LABEL {
        return Err("Only local settings may report readiness".into());
    }
    {
        let state = app.state::<PanelState>();
        let mut queue = state.0.lock().map_err(|_| "Settings lock poisoned")?;
        if queue.active.is_none() {
            return Ok(());
        }
        if queue.revision != revision {
            drop(queue);
            // The child listener is now installed: replay an update lost during initial loading.
            return update_context(&app);
        }
        queue.ready = Some(revision);
    }
    reveal(&app, revision)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn document_close_is_a_barrier_not_overwritten_by_layout_bursts() {
        let mut queue = Queue::default();
        queue.push(Request::Hide);
        queue.push(Request::Close);
        queue.push(Request::Hide);
        assert!(matches!(queue.take(), Some(Request::Close)));
        assert!(matches!(queue.take(), Some(Request::Hide)));
        assert!(queue.take().is_none());
    }
    #[test]
    fn reap_hidden_only_fires_when_still_hidden_at_matching_sequence() {
        let mut queue = Queue {
            visible: false,
            hide_seq: 5,
            ..Queue::default()
        };
        assert!(queue.should_reap(5));
        assert!(!queue.should_reap(4));
        queue.push(Request::ReapHidden(5));
        assert!(matches!(queue.take(), Some(Request::ReapHidden(5))));
        queue.visible = true;
        queue.push(Request::ReapHidden(5));
        assert!(queue.take().is_none());
        queue.visible = false;
        queue.push(Request::Hide);
        queue.push(Request::ReapHidden(5));
        assert!(matches!(queue.take(), Some(Request::Hide)));
    }
    #[test]
    fn readiness_never_reopens_hidden_stale_or_pending_content() {
        let mut queue = Queue {
            visible: true,
            revision: 3,
            ready: Some(3),
            ..Queue::default()
        };
        assert!(queue.may_reveal(3));
        assert!(!queue.may_reveal(2));
        queue.visible = false;
        assert!(!queue.may_reveal(3));
        queue.visible = true;
        queue.ready = None;
        assert!(!queue.may_reveal(3));
        queue.ready = Some(3);
        queue.push(Request::Close);
        assert!(!queue.may_reveal(3));
        queue.take();
        queue.push(Request::Hide);
        assert!(!queue.may_reveal(3));
    }
}

#[tauri::command]
pub fn set_gateway_settings_busy(
    app: AppHandle,
    webview: Webview,
    busy: bool,
    revision: u64,
) -> Result<(), String> {
    if webview.label() != LABEL {
        return Err("Only the local settings view may report its state".into());
    }
    let state = app.state::<PanelState>();
    let queue = state.0.lock().map_err(|_| "Settings lock poisoned")?;
    if !queue.visible || queue.revision != revision || queue.close_pending {
        return Ok(());
    }
    drop(queue);
    notify(
        &app,
        if busy {
            "window.dispatchEvent(new CustomEvent('gateway:settings-busy',{detail:true}))"
        } else {
            "window.dispatchEvent(new CustomEvent('gateway:settings-busy',{detail:false}))"
        },
    );
    Ok(())
}

#[tauri::command]
pub fn set_gateway_settings_height(
    app: AppHandle,
    webview: Webview,
    height: u32,
    revision: u64,
) -> Result<(), String> {
    if webview.label() != LABEL {
        return Err("Only the local settings view may report its height".into());
    }
    let clamped = height.clamp(40, 1200);
    let updated_layout = {
        let state = app.state::<PanelState>();
        let mut queue = state.0.lock().map_err(|_| "Settings lock poisoned")?;
        if !queue.visible || queue.revision != revision || queue.close_pending {
            return Ok(());
        }
        queue.active.as_mut().and_then(|active| {
            (active.height.abs_diff(clamped) > 1).then(|| {
                active.height = clamped;
                active.clone()
            })
        })
    };
    if let (Some(layout), Some(window), Some(view)) = (
        updated_layout,
        app.get_window("gateway-console"),
        app.get_webview(LABEL),
    ) {
        if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
            if let Some(bounds) = layout.bounds(size.to_logical(scale)) {
                let _ = view.set_bounds(bounds);
            }
        }
    }
    notify(
        &app,
        &format!(
            "window.dispatchEvent(new CustomEvent('gateway:settings-height',{{detail:{clamped}}}))"
        ),
    );
    Ok(())
}
