use super::{
    model::{menu, TrayAction},
    session,
};
use std::{
    ptr::null,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::*};

#[test]
fn menu_marks_language_and_actual_startup_state() {
    let rows = menu(false, Some(true));
    assert_eq!(
        rows.iter().map(|r| r.label).collect::<Vec<_>>(),
        ["打开", "语言", "设置", "自启动", "退出"]
    );
    assert!(rows[1].children.as_ref().unwrap()[0].checked);
    assert_eq!(rows[3].action, Some(TrayAction::Autostart(false)));
    assert!(rows[3].checked && !menu(true, None)[3].enabled);
}

// Real HWNDs, synthetic pointer messages. Do not activate a test owner or click
// the user's taskbar. Validate creation, submenu lifetime, selection and cleanup.
#[test]
fn popup_and_hover_cascade_leave_foreground_unchanged() {
    let class: Vec<u16> = "GatewayNeuroTrayMenu\0".encode_utf16().collect();
    let foreground = unsafe { GetForegroundWindow() } as usize;
    let thread = std::thread::spawn(move || {
        session::track(
            menu(false, Some(false)),
            POINT { x: 100, y: 210 },
            96,
            foreground as _,
            true,
        )
    });
    let find = |other: usize| {
        let start = Instant::now();
        loop {
            let mut last = std::ptr::null_mut();
            loop {
                last = unsafe { FindWindowExW(std::ptr::null_mut(), last, class.as_ptr(), null()) };
                if last.is_null() {
                    break;
                }
                let mut pid = 0;
                unsafe {
                    GetWindowThreadProcessId(last, &mut pid);
                }
                if pid == std::process::id()
                    && last as usize != other
                    && unsafe { IsWindowVisible(last) } != 0
                {
                    return last;
                }
            }
            assert!(
                start.elapsed() < Duration::from_secs(3),
                "native tray panel missing"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let root = find(0);
    let assert_passive = |hwnd| unsafe {
        assert_ne!(
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE,
            0
        );
        assert_eq!(GetForegroundWindow() as usize, foreground);
        assert_eq!(
            SendMessageW(hwnd, WM_MOUSEACTIVATE, 0, 0),
            MA_NOACTIVATE as isize
        );
    };
    assert_passive(root);
    let second_row = 20 | (42 << 16);
    unsafe {
        PostMessageW(root, WM_MOUSEMOVE, 0, second_row);
    }
    let sub = find(root as usize);
    assert_passive(sub);
    unsafe {
        PostMessageW(sub, WM_LBUTTONDOWN, 1, second_row);
        PostMessageW(sub, WM_LBUTTONUP, 0, second_row);
    }
    assert_eq!(
        thread.join().unwrap().unwrap(),
        Some(TrayAction::Language(true))
    );
    assert_eq!(unsafe { IsWindow(root) | IsWindow(sub) }, 0);
}
