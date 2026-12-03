//! Loom-style cascading selection; the non-activating message pump lives in input.rs.
use super::{
    model::*,
    win32_window::{create_popup_page, monitor_work_area, PopupPage},
};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::{HWND, POINT};
struct TrayPopupSession {
    owner: HWND,
    dpi: u32,
    root: PopupPage,
    submenu: RefCell<Option<PopupPage>>,
    pressed: Cell<Option<(usize, usize)>>,
    selected: Cell<Option<TrayAction>>,
    closed: Cell<bool>,
}

impl TrayPopupSession {
    fn open(
        items: Vec<TrayMenuItem>,
        anchor: POINT,
        dpi: u32,
        light: bool,
    ) -> Result<Self, String> {
        let owner = std::ptr::null_mut();
        let work = monitor_work_area(anchor.x, anchor.y)?;
        let root = create_popup_page(owner, dpi, items, None, light, |w, h| {
            place_tray_root_popup(anchor.x, anchor.y, w, h, work)
        })?;
        Ok(Self {
            owner,
            dpi,
            root,
            submenu: RefCell::new(None),
            pressed: Cell::new(None),
            selected: Cell::new(None),
            closed: Cell::new(false),
        })
    }

    fn check_health(&self) -> bool {
        if self.closed.get() || !self.root.alive() || self.root.state.canceled.get() {
            self.closed.set(true);
            return false;
        }
        if let Some(sub) = self.submenu.borrow().as_ref() {
            if !sub.alive() || sub.state.canceled.get() {
                self.closed.set(true);
                return false;
            }
        }
        true
    }

    fn open_submenu(&self, root_index: usize) -> Result<(), String> {
        if self
            .submenu
            .borrow()
            .as_ref()
            .is_some_and(|sub| sub.parent_index == Some(root_index))
        {
            return Ok(());
        }
        *self.submenu.borrow_mut() = None;
        let Some(children) = self
            .root
            .state
            .items
            .get(root_index)
            .filter(|item| item.enabled)
            .and_then(|item| item.children.clone())
        else {
            return Ok(());
        };
        let parent_row = PixelRect {
            left: self.root.bounds.left,
            top: self.root.bounds.top + root_index as i32 * self.root.state.row_height,
            right: self.root.bounds.right,
            bottom: self.root.bounds.top + (root_index as i32 + 1) * self.root.state.row_height,
        };
        let work = monitor_work_area(parent_row.left, parent_row.top)?;
        let sub = create_popup_page(
            self.owner,
            self.dpi,
            children,
            Some(root_index),
            self.root.state.light,
            |w, h| place_submenu_popup(parent_row, w, h, work),
        )?;
        *self.submenu.borrow_mut() = Some(sub);
        Ok(())
    }

    fn hit_test(&self, screen_x: i32, screen_y: i32) -> Option<(usize, usize)> {
        if let Some(sub) = self.submenu.borrow().as_ref() {
            if let Some(idx) = hit_test_row(
                sub.bounds,
                sub.state.row_height,
                sub.state.items.len(),
                screen_x,
                screen_y,
            ) {
                return sub.state.items[idx].enabled.then_some((1, idx));
            }
            if sub.bounds.contains(screen_x, screen_y) {
                return None;
            }
        }
        let idx = hit_test_row(
            self.root.bounds,
            self.root.state.row_height,
            self.root.state.items.len(),
            screen_x,
            screen_y,
        )?;
        self.root.state.items[idx].enabled.then_some((0, idx))
    }

    fn contains_point(&self, screen_x: i32, screen_y: i32) -> bool {
        self.root.bounds.contains(screen_x, screen_y)
            || self
                .submenu
                .borrow()
                .as_ref()
                .is_some_and(|sub| sub.bounds.contains(screen_x, screen_y))
    }

    fn on_mouse_move(&self, screen_x: i32, screen_y: i32) {
        if let Some(sub) = self.submenu.borrow().as_ref() {
            if sub.bounds.contains(screen_x, screen_y) {
                let idx = hit_test_row(
                    sub.bounds,
                    sub.state.row_height,
                    sub.state.items.len(),
                    screen_x,
                    screen_y,
                )
                .filter(|&i| sub.state.items[i].enabled);
                sub.set_focused(idx);
                return;
            }
        }
        if self.root.bounds.contains(screen_x, screen_y) {
            let idx = hit_test_row(
                self.root.bounds,
                self.root.state.row_height,
                self.root.state.items.len(),
                screen_x,
                screen_y,
            )
            .filter(|&i| self.root.state.items[i].enabled);
            self.root.set_focused(idx);
            match idx {
                Some(i) if self.root.state.items[i].children.is_some() => {
                    let _ = self.open_submenu(i);
                }
                _ => *self.submenu.borrow_mut() = None,
            }
            return;
        }
        if let Some(sub) = self.submenu.borrow().as_ref() {
            sub.set_focused(None);
            self.root.set_focused(sub.parent_index);
        } else {
            self.root.set_focused(None);
        }
    }

    fn activate_item(&self, level: usize, index: usize) {
        if level == 1 {
            if let Some(action) = self
                .submenu
                .borrow()
                .as_ref()
                .and_then(|sub| sub.state.items.get(index))
                .filter(|item| item.enabled)
                .and_then(|item| item.action)
            {
                self.selected.set(Some(action));
                self.closed.set(true);
            }
            return;
        }
        let Some(item) = self.root.state.items.get(index).filter(|item| item.enabled) else {
            return;
        };
        if item.children.is_some() {
            let _ = self.open_submenu(index);
        } else if let Some(action) = item.action {
            self.selected.set(Some(action));
            self.closed.set(true);
        }
    }

    fn expand_focused_submenu(&self) {
        let Some(idx) = self.root.state.focused.get() else {
            return;
        };
        if self.root.state.items[idx].children.is_some() && self.open_submenu(idx).is_ok() {
            if let Some(sub) = self.submenu.borrow().as_ref() {
                sub.set_focused(step_focus(&sub.state.items, None, 1));
            }
        }
    }

    fn on_key_down(&self, vk: u32) {
        let in_submenu = self.submenu.borrow().is_some();
        match vk {
            0x1B => {
                if in_submenu {
                    *self.submenu.borrow_mut() = None;
                } else {
                    self.closed.set(true);
                }
            }
            0x25 if in_submenu => *self.submenu.borrow_mut() = None,
            0x26 | 0x28 => {
                let step: isize = if vk == 0x26 { -1 } else { 1 };
                if let Some(sub) = self.submenu.borrow().as_ref() {
                    sub.set_focused(step_focus(&sub.state.items, sub.state.focused.get(), step));
                } else {
                    let next =
                        step_focus(&self.root.state.items, self.root.state.focused.get(), step);
                    self.root.set_focused(next);
                }
            }
            0x27 if !in_submenu => self.expand_focused_submenu(),
            0x0D | 0x20 => {
                if in_submenu {
                    let idx = self
                        .submenu
                        .borrow()
                        .as_ref()
                        .and_then(|sub| sub.state.focused.get());
                    if let Some(idx) = idx {
                        self.activate_item(1, idx);
                    }
                } else if self
                    .root
                    .state
                    .focused
                    .get()
                    .is_some_and(|i| self.root.state.items[i].children.is_some())
                {
                    self.expand_focused_submenu();
                } else if let Some(idx) = self.root.state.focused.get() {
                    self.activate_item(0, idx);
                }
            }
            0x12 | 0x79 => self.closed.set(true),
            _ => {}
        }
    }
}

fn step_focus(items: &[TrayMenuItem], current: Option<usize>, step: isize) -> Option<usize> {
    let count = items.len();
    if count == 0 {
        return None;
    }
    let start = current
        .map(|i| i as isize)
        .unwrap_or(if step > 0 { -1 } else { 0 });
    (1..=count)
        .map(|offset| (start + step * offset as isize).rem_euclid(count as isize) as usize)
        .find(|&idx| items[idx].enabled)
}

#[path = "input.rs"]
mod input;
pub(super) use input::track;
