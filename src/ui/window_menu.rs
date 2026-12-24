// SPDX-License-Identifier: BSD-3-Clause
//! A window-specific main menu with the Application default, following Cutefish.
//! Native protocol transport is provided only when the GPUI backend owns the
//! extension queue for the exact live xdg_toplevel. Stock GPUI keeps the shared
//! model available to render as a local fallback.
use crate::ui::menu::Menu;
use gpui::{App, Global, Window};
use std::{cell::RefCell, rc::Rc};
type Model = Rc<RefCell<Menu>>;
#[derive(Default)]
struct ApplicationMenu(Option<Model>);
impl Global for ApplicationMenu {}
pub(super) fn set_app_menu(menu: Option<Model>, cx: &mut App) {
    cx.set_global(ApplicationMenu(menu));
}
pub(super) fn app_menu(cx: &App) -> Option<Model> {
    cx.try_global::<ApplicationMenu>().and_then(|m| m.0.clone())
}

pub struct WindowMenu {
    menu: Model,
    native_error: Option<String>,
    #[cfg(all(target_os = "linux", feature = "native-main-menu"))]
    native: Option<gpui_linux::WaylandToplevelExtension<crate::wayland::main_menu::MainMenuMirror>>,
}
impl WindowMenu {
    pub fn new(window: &Window, cx: &App, override_menu: Option<Model>) -> Self {
        let menu = override_menu
            .or_else(|| app_menu(cx))
            .unwrap_or_else(|| Rc::new(RefCell::new(Menu::new())));
        #[cfg(all(target_os = "linux", feature = "native-main-menu"))]
        let (native, native_error) = match gpui_linux::attach_wayland_toplevel_extension(
            window,
            |conn, globals, surface, toplevel| {
                crate::wayland::main_menu::MainMenuMirror::for_xdg_toplevel(
                    conn, globals, surface, toplevel, &menu,
                )
                .map_err(|e| std::io::Error::other(e).into())
            },
            |mirror| {
                mirror
                    .dispatch_pending()
                    .map_err(|e| std::io::Error::other(e).into())
            },
        ) {
            Ok(binding) => (binding, None),
            Err(err) => (None, Some(err.to_string())),
        };
        #[cfg(not(all(target_os = "linux", feature = "native-main-menu")))]
        let native_error = {
            let _ = window;
            None
        };
        Self {
            menu,
            native_error,
            #[cfg(all(target_os = "linux", feature = "native-main-menu"))]
            native,
        }
    }
    pub fn model(&self) -> &Model {
        &self.menu
    }
    pub fn is_native(&self) -> bool {
        #[cfg(all(target_os = "linux", feature = "native-main-menu"))]
        {
            self.native
                .as_ref()
                .is_some_and(|native| native.with_mut(|_| ()).is_some())
        }
        #[cfg(not(all(target_os = "linux", feature = "native-main-menu")))]
        {
            false
        }
    }
    pub fn native_error(&self) -> Option<&str> {
        self.native_error.as_deref()
    }
    /// Match Window::setMainMenu overriding the Application default; None inherits it.
    pub fn set_main_menu(&mut self, override_menu: Option<Model>, cx: &App) -> Result<(), String> {
        self.menu = override_menu
            .or_else(|| app_menu(cx))
            .unwrap_or_else(|| Rc::new(RefCell::new(Menu::new())));
        #[cfg(all(target_os = "linux", feature = "native-main-menu"))]
        if let Some(binding) = &self.native {
            if let Some(result) = binding.with_mut(|mirror| mirror.replace_source(&self.menu)) {
                result?;
            }
        }
        Ok(())
    }
    /// Before delivering a queued native menu action, pass its genuine compositor
    /// activation serial to GPUI. A local fallback has no such serial.
    pub fn accept_activation(&self, window: &Window) -> bool {
        #[cfg(all(target_os = "linux", feature = "native-main-menu"))]
        if let Some(binding) = &self.native
            && let Some(Some(serial)) = binding.with_mut(|mirror| mirror.take_input_serial())
        {
            return gpui_linux::note_wayland_toplevel_activation(window, serial);
        }
        let _ = window;
        false
    }
    /// Call after changing menu item state. The platform also pumps native events
    /// independently of the widget's paint/update cadence.
    pub fn sync(&mut self) -> Result<(), String> {
        #[cfg(all(target_os = "linux", feature = "native-main-menu"))]
        if let Some(binding) = &self.native {
            if let Some(result) = binding.with_mut(|mirror| {
                mirror.sync();
                mirror.flush()
            }) {
                result?;
            }
        }
        Ok(())
    }
}
