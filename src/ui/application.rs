//! Per-application Lawn state. GPUI owns the display connection and event loop.
use std::{ffi::OsString, path::Path};
#[derive(Debug)]
pub struct Application {
    arguments: Vec<OsString>,
    application_id: String,
    activation_token: Option<OsString>,
}
impl Default for Application {
    fn default() -> Self {
        Self::new(std::env::args_os())
    }
}
impl Application {
    pub fn new(arguments: impl IntoIterator<Item = OsString>) -> Self {
        Self {
            arguments: arguments.into_iter().collect(),
            application_id: std::env::current_exe()
                .ok()
                .as_deref()
                .and_then(Path::file_name)
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned(),
            activation_token: None,
        }
    }
    pub fn arguments(&self) -> &[OsString] {
        &self.arguments
    }
    pub fn application_id(&self) -> &str {
        &self.application_id
    }
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.application_id = id.into();
        self
    }
    /// The launcher/host consumes XDG_ACTIVATION_TOKEN before threads start and hands it here.
    /// GPUI's own platform consumes launch credentials; this wrapper does not mutate process env.
    pub fn set_activation_token(&mut self, token: impl Into<OsString>) {
        self.activation_token = Some(token.into())
    }
    pub fn take_activation_token(&mut self) -> Option<OsString> {
        self.activation_token.take()
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::*;
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{
        AnyWindowHandle, App, Bounds, DisplayEvent, DisplayId, Global, Menu, MenuItem, Pixels,
        Subscription,
    };
    impl Global for Application {}
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DockMenuUnsupported;
    #[derive(Clone, Debug)]
    pub struct Screen {
        pub id: DisplayId,
        pub geometry: Bounds<Pixels>,
        pub work_area: Bounds<Pixels>,
        pub primary: bool,
    }
    impl Application {
        pub fn install(self, cx: &mut App) {
            super::super::init(cx);
            cx.set_global(self)
        }
        /// Install using the process's locale categories only. An already
        /// installed legacy language owner is never replaced or reinterpreted.
        pub fn install_with_process_locale(self, cx: &mut App) -> bool {
            if !super::super::application_language::ApplicationLanguage::install_process(cx) {
                return false;
            }
            self.install(cx);
            true
        }
        /// Accept gpui_platform::application() or another actual GPUI host.
        pub fn run(self, host: gpui::Application, on_started: impl FnOnce(&mut App) + 'static) {
            host.run(move |cx| {
                self.install(cx);
                on_started(cx)
            })
        }
        pub fn current(cx: &App) -> &Self {
            cx.global::<Self>()
        }
        pub fn set_application_id(id: impl Into<String>, cx: &mut App) {
            let id = id.into();
            cx.global_mut::<Self>().application_id = id.clone();
            cx.defer(move |cx| {
                for handle in cx.windows() {
                    if let Some(h) = handle.downcast::<crate::ui::window::Window>() {
                        let _ = h.update(cx, |s, w, _| {
                            if !s.is_popup() {
                                w.set_app_id(&id)
                            }
                        });
                    }
                }
            });
        }
        pub fn windows(cx: &App) -> Vec<AnyWindowHandle> {
            cx.windows()
        }
        pub fn screens(cx: &App) -> Vec<Screen> {
            let primary = cx.primary_display().map(|d| d.id());
            cx.displays()
                .into_iter()
                .map(|d| Screen {
                    id: d.id(),
                    geometry: d.bounds(),
                    work_area: d.visible_bounds(),
                    primary: Some(d.id()) == primary,
                })
                .collect()
        }
        pub fn screens_changed(
            cx: &App,
            callback: impl FnMut(DisplayEvent, &mut App) + 'static,
        ) -> Subscription {
            cx.observe_displays(callback)
        }
        pub fn set_main_menu(cx: &App, menus: impl IntoIterator<Item = Menu>) {
            cx.set_menus(menus)
        }
        pub fn set_dock_menu(cx: &App, menu: Vec<MenuItem>) -> Result<(), DockMenuUnsupported> {
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            {
                let _ = (cx, menu);
                Err(DockMenuUnsupported)
            }
            #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
            {
                cx.set_dock_menu(menu);
                Ok(())
            }
        }
        pub fn quit(cx: &App) {
            cx.quit()
        }
    }
}
