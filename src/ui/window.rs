// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::geometry::SizeF;
pub const INITIAL_SIZE: SizeF = SizeF {
    width: 640.,
    height: 480.,
};
pub const MAXIMUM_SIZE: SizeF = SizeF {
    width: 16777215.,
    height: 16777215.,
};
#[cfg(feature = "gpui-fast")]
pub use native::*;
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        application::Application,
        platform_window::{PopupPlacement, WindowStates},
        theme::Theme,
        window_restore::{SAVE_DELAY, WindowRestore},
    };
    use gpui::{
        AnyView, App, AppContext, Bounds, Context, EventEmitter, IntoElement, ParentElement,
        Render, Rgba, Styled, Task, TitlebarOptions, Window as NativeWindow,
        WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowKind,
        WindowOptions, div, px, size,
    };
    use std::rc::Rc;
    #[derive(Clone)]
    pub struct WindowSpec {
        pub title: String,
        pub size: SizeF,
        pub minimum_size: SizeF,
        pub maximum_size: SizeF,
        pub restore: Option<WindowRestore>,
        pub appearance: WindowBackgroundAppearance,
    }
    impl Default for WindowSpec {
        fn default() -> Self {
            Self {
                title: String::new(),
                size: INITIAL_SIZE,
                minimum_size: SizeF::default(),
                maximum_size: MAXIMUM_SIZE,
                restore: None,
                appearance: WindowBackgroundAppearance::Opaque,
            }
        }
    }
    impl WindowSpec {
        pub fn restore_size(&mut self, app_id: &str, window_id: impl Into<String>) {
            self.restore = WindowRestore::for_application(app_id, window_id)
        }
        pub fn options(&self, kind: WindowKind, cx: &App) -> WindowOptions {
            let popup = matches!(kind, WindowKind::AnchoredPopup(_));
            let (sz, max) = if !popup && let Some(r) = self.restore.as_ref() {
                r.load(self.size, self.minimum_size, self.maximum_size)
            } else {
                (self.size, false)
            };
            let bounds = Bounds::centered(
                None,
                size(px(sz.width.round() as f32), px(sz.height.round() as f32)),
                cx,
            );
            WindowOptions {
                window_bounds: Some(if max {
                    WindowBounds::Maximized(bounds)
                } else {
                    WindowBounds::Windowed(bounds)
                }),
                kind,
                titlebar: Some(TitlebarOptions {
                    title: Some(self.title.clone().into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: Some(WindowDecorations::Client),
                window_background: self.appearance,
                is_resizable: self.minimum_size != self.maximum_size,
                window_min_size: Some(size(
                    px(self.minimum_size.width.ceil() as f32),
                    px(self.minimum_size.height.ceil() as f32),
                )),
                app_id: cx
                    .try_global::<Application>()
                    .map(|a| a.application_id().to_owned()),
                ..Default::default()
            }
        }
        pub fn show(
            self,
            cx: &mut App,
            content: impl FnOnce(&mut NativeWindow, &mut App) -> AnyView + 'static,
        ) -> Task<gpui::Result<WindowHandle<Window>>> {
            self.open(WindowKind::Normal, cx, content)
        }
        pub fn show_popup(
            self,
            parent: &NativeWindow,
            p: PopupPlacement,
            grab: bool,
            cx: &mut App,
            content: impl FnOnce(&mut NativeWindow, &mut App) -> AnyView + 'static,
        ) -> Task<gpui::Result<WindowHandle<Window>>> {
            self.open(p.native(parent.window_handle(), grab), cx, content)
        }
        fn open(
            self,
            kind: WindowKind,
            cx: &mut App,
            content: impl FnOnce(&mut NativeWindow, &mut App) -> AnyView + 'static,
        ) -> Task<gpui::Result<WindowHandle<Window>>> {
            let popup = matches!(kind, WindowKind::AnchoredPopup(_));
            let options = self.options(kind, cx);
            cx.open_window(options, move |w, cx| {
                let view = content(w, cx);
                cx.new(|cx| Window::new(self, popup, view, w, cx))
            })
        }
    }
    #[derive(Clone, Debug)]
    pub enum WindowEvent {
        BoundsChanged,
        StatesChanged(WindowStates),
        SaveFailed(String),
    }
    pub struct Window {
        content: AnyView,
        popup: bool,
        states: WindowStates,
        restore: Option<WindowRestore>,
        last_size: SizeF,
        save_task: Option<Task<()>>,
        close: Option<Rc<dyn Fn(&mut NativeWindow, &mut App)>>,
        appearance: WindowBackgroundAppearance,
    }
    impl EventEmitter<WindowEvent> for Window {}
    fn logical(w: &NativeWindow) -> SizeF {
        let s = w.viewport_size();
        SizeF {
            width: f32::from(s.width) as f64,
            height: f32::from(s.height) as f64,
        }
    }
    impl Window {
        pub fn new(
            spec: WindowSpec,
            popup: bool,
            content: AnyView,
            w: &mut NativeWindow,
            cx: &mut Context<Self>,
        ) -> Self {
            cx.observe_window_bounds(w, |s, w, cx| s.bounds_changed(w, cx))
                .detach();
            cx.observe_window_activation(w, |s, w, cx| s.states_changed(w, cx))
                .detach();
            let weak = cx.weak_entity();
            w.on_window_should_close(cx, move |w, cx| {
                let _ = weak.update(cx, |s, cx| {
                    if let Some(cb) = s.close.clone() {
                        cb(w, cx)
                    } else if !s.popup {
                        cx.quit()
                    } else {
                        w.remove_window()
                    }
                });
                false
            });
            Self {
                content,
                popup,
                states: WindowStates::read(w),
                restore: if popup { None } else { spec.restore },
                last_size: logical(w),
                save_task: None,
                close: None,
                appearance: spec.appearance,
            }
        }
        pub fn set_content_view(&mut self, content: AnyView, cx: &mut Context<Self>) {
            self.content = content;
            cx.notify()
        }
        pub fn is_popup(&self) -> bool {
            self.popup
        }
        pub fn on_close_requested(
            &mut self,
            callback: impl Fn(&mut NativeWindow, &mut App) + 'static,
        ) {
            self.close = Some(Rc::new(callback))
        }
        pub fn set_maximized(w: &NativeWindow, value: bool) {
            if w.is_maximized() != value {
                w.zoom_window()
            }
        }
        pub fn set_full_screen(w: &NativeWindow, value: bool) {
            if w.is_fullscreen() != value {
                w.toggle_fullscreen()
            }
        }
        /// Requests pointer/touch passthrough on the live native Wayland window.
        pub fn set_input_transparent(w: &mut NativeWindow, transparent: bool) {
            crate::ui::platform_window::set_input_transparent(w, transparent);
        }
        pub fn resize(w: &mut NativeWindow, s: SizeF) {
            w.resize(size(
                px(s.width.round() as f32),
                px(s.height.round() as f32),
            ))
        }
        pub fn states(&self) -> WindowStates {
            self.states
        }
        pub fn set_background_appearance(
            &mut self,
            appearance: WindowBackgroundAppearance,
            w: &NativeWindow,
            cx: &mut Context<Self>,
        ) {
            self.appearance = appearance;
            w.set_background_appearance(appearance);
            cx.notify()
        }
        fn states_changed(&mut self, w: &NativeWindow, cx: &mut Context<Self>) {
            let next = WindowStates::read(w);
            if self.states == next {
                return;
            }
            if next.maximized != self.states.maximized
                && let Some(r) = &self.restore
                && let Err(e) = r.save_maximized(next.maximized, next.full_screen)
            {
                cx.emit(WindowEvent::SaveFailed(e.to_string()))
            }
            self.states = next;
            cx.emit(WindowEvent::StatesChanged(next));
            cx.notify()
        }
        fn bounds_changed(&mut self, w: &mut NativeWindow, cx: &mut Context<Self>) {
            self.states_changed(w, cx);
            let sz = logical(w);
            if self.last_size == sz {
                return;
            }
            self.last_size = sz;
            cx.emit(WindowEvent::BoundsChanged);
            self.save_task.take();
            if self.states.maximized || self.states.full_screen {
                return;
            }
            if let Some(r) = self.restore.clone() {
                let timer = cx.background_executor().timer(SAVE_DELAY);
                self.save_task = Some(cx.spawn_in(w, async move |weak, cx| {
                    timer.await;
                    let _ = weak.update_in(cx, |s, w, cx| {
                        let state = WindowStates::read(w);
                        if let Err(e) = r.save_size(s.last_size, state.maximized, state.full_screen)
                        {
                            cx.emit(WindowEvent::SaveFailed(e.to_string()))
                        }
                    });
                }));
            }
        }
    }
    impl Render for Window {
        fn render(&mut self, _: &mut NativeWindow, cx: &mut Context<Self>) -> impl IntoElement {
            let mut root = div().relative().size_full();
            if self.appearance == WindowBackgroundAppearance::Opaque {
                root = root.bg(Rgba::from(Theme::current(cx).background));
            }
            root.child(self.content.clone())
        }
    }
}
