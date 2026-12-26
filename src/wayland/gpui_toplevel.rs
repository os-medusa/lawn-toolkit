// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Scoped protocol access to a known GPUI normal window. Never guesses the role of
//! an arbitrary existing window or retains a raw pointer after its borrow ends.
use super::{main_menu::MainMenuMirror, surface_extensions::SurfaceExtensions};
use crate::ui::menu::Menu;
use gpui::{
    App, Entity, Render, Subscription, Task, Window, WindowHandle, WindowId, WindowKind,
    WindowOptions,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
pub struct NormalToplevel {
    window: WindowId,
    alive: Rc<Cell<bool>>,
    _closed: Subscription,
}
impl NormalToplevel {
    /// Opens an ordinary GPUI window and supplies a role witness for this window only.
    pub fn open<V: Render + 'static>(
        cx: &mut App,
        mut options: WindowOptions,
        build: impl FnOnce(&mut Window, &mut App, Self) -> Entity<V> + 'static,
    ) -> Task<gpui::Result<WindowHandle<V>>> {
        options.kind = WindowKind::Normal;
        cx.open_window(options, move |w, cx| {
            let window = w.window_handle().window_id();
            let alive = Rc::new(Cell::new(true));
            let flag = alive.clone();
            let closed = cx.on_window_closed(move |_, id| {
                if id == window {
                    flag.set(false)
                }
            });
            build(
                w,
                cx,
                Self {
                    window,
                    alive,
                    _closed: closed,
                },
            )
        })
    }
    /// Does one-time registry discovery. Keep this *within* the owner window's borrow.
    /// There is deliberately no 'static conversion or timer reading the host display.
    pub fn main_menu<'w>(
        &self,
        w: &'w Window,
        menu: &Rc<RefCell<Menu>>,
    ) -> Result<Option<ScopedMainMenu<'w>>, String> {
        self.menu_for_role(w, menu, false)
    }
    /// A separate, app-provided Dock context menu on this exact normal window.
    pub fn dock_menu<'w>(
        &self,
        w: &'w Window,
        menu: &Rc<RefCell<Menu>>,
    ) -> Result<Option<ScopedMainMenu<'w>>, String> {
        self.menu_for_role(w, menu, true)
    }
    fn menu_for_role<'w>(
        &self,
        w: &'w Window,
        menu: &Rc<RefCell<Menu>>,
        dock: bool,
    ) -> Result<Option<ScopedMainMenu<'w>>, String> {
        if !self.alive.get() || self.window != w.window_handle().window_id() {
            return Err("different or closed GPUI window".into());
        }
        let kept = SurfaceExtensions::attach(w).map_err(|e| e.to_string())?;
        let Some(mirror) = kept.menu_on_verified_toplevel(menu, dock)? else {
            return Ok(None);
        };
        Ok(Some(ScopedMainMenu {
            mirror,
            _kept: kept,
        }))
    }
}
pub struct ScopedMainMenu<'a> {
    mirror: MainMenuMirror,
    _kept: SurfaceExtensions<'a>,
}
impl ScopedMainMenu<'_> {
    pub fn sync(&mut self) -> Result<(), String> {
        self.mirror.sync();
        self.mirror.flush()
    }
    pub fn dispatch_pending(&mut self) -> Result<usize, String> {
        self.mirror.dispatch_pending()
    }
    pub fn set_dock_badge(&self, count: u32) -> Result<bool, String> {
        self.mirror.set_dock_badge(count)
    }
    pub fn last_input_serial(&self) -> Option<u32> {
        self.mirror.last_input_serial
    }
}
