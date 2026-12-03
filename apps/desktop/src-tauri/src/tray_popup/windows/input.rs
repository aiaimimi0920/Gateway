use super::{TrayAction, TrayMenuItem, TrayPopupSession};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::ClientToScreen,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_LBUTTON,
            VK_MBUTTON, VK_RBUTTON,
        },
        WindowsAndMessaging::*,
    },
};

// Only menu navigation keys, and only while this popup is present. Explorer keeps
// focus; no keyboard hook, focus transfer, mouse capture, or swallowed outside click.
struct Watch {
    hwnd: HWND,
    keys: Vec<i32>,
}
impl Watch {
    fn new(hwnd: HWND) -> Result<Self, String> {
        if unsafe { SetTimer(hwnd, 1, 25, None) } == 0 {
            return Err("Cannot start tray dismissal timer".into());
        }
        let mut watch = Self { hwnd, keys: vec![] };
        for key in [0x1B, 0x25, 0x26, 0x27, 0x28, 0x0D, 0x20] {
            if unsafe { RegisterHotKey(hwnd, key, MOD_NOREPEAT, key as u32) } != 0 {
                watch.keys.push(key);
            }
        }
        Ok(watch)
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            for key in &self.keys {
                UnregisterHotKey(self.hwnd, *key);
            }
            KillTimer(self.hwnd, 1);
        }
    }
}

pub(crate) fn track(
    items: Vec<TrayMenuItem>,
    anchor: POINT,
    dpi: u32,
    foreground: HWND,
    light: bool,
) -> Result<Option<TrayAction>, String> {
    let menu = TrayPopupSession::open(items, anchor, dpi, light)?;
    let _watch = Watch::new(menu.root.hwnd)?;
    let mut button = None;
    while menu.check_health() && unsafe { GetForegroundWindow() } == foreground {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        let status = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if status == -1 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        if status == 0 {
            break;
        }
        if unsafe { GetForegroundWindow() } != foreground {
            break;
        }
        let ours = msg.hwnd == menu.root.hwnd
            || menu
                .submenu
                .borrow()
                .as_ref()
                .is_some_and(|p| p.hwnd == msg.hwnd);
        match msg.message {
            WM_TIMER if msg.hwnd == menu.root.hwnd && msg.wParam == 1 => {
                let mut pt = POINT::default();
                if unsafe { GetCursorPos(&mut pt) } == 0 {
                    break;
                }
                if !menu.contains_point(pt.x, pt.y)
                    && [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
                        .iter()
                        .any(|k| unsafe { GetAsyncKeyState(*k as i32) } < 0)
                {
                    break;
                }
            }
            WM_HOTKEY if msg.hwnd == menu.root.hwnd => menu.on_key_down(msg.wParam as u32),
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP
                if ours =>
            {
                let mut pt = POINT {
                    x: msg.lParam as i16 as i32,
                    y: (msg.lParam >> 16) as i16 as i32,
                };
                if unsafe { ClientToScreen(msg.hwnd, &mut pt) } == 0 {
                    break;
                }
                match msg.message {
                    WM_MOUSEMOVE => menu.on_mouse_move(pt.x, pt.y),
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                        button = Some(msg.message);
                        menu.pressed.set(menu.hit_test(pt.x, pt.y));
                    }
                    _ => {
                        let down = if msg.message == WM_LBUTTONUP {
                            WM_LBUTTONDOWN
                        } else {
                            WM_RBUTTONDOWN
                        };
                        let selected = menu.pressed.take();
                        if button.take() == Some(down) {
                            if let Some((level, i)) =
                                selected.filter(|t| Some(*t) == menu.hit_test(pt.x, pt.y))
                            {
                                menu.activate_item(level, i);
                            }
                        }
                    }
                }
            }
            _ => unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
    Ok(menu.selected.get())
}
