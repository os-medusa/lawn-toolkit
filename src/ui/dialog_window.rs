// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cutefish dialogs use GPUI modal windows and their own alert content, not a
//! platform message box that would replace the original buttons and geometry.
use super::geometry::{Color, RectF};
pub const ALERT_WIDTH: f64 = 260.;
pub const CONTROLS_HEIGHT: f64 = 42.;
fn rect(x: f64, y: f64, width: f64, height: f64) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}
pub fn pressed_accent(color: Color, dark: bool) -> Color {
    let blend = |v: u8| {
        (f64::from(v) + ((if dark { 255. } else { 0. }) - f64::from(v)) * 0.1).round() as u8
    };
    Color {
        r: blend(color.r),
        g: blend(color.g),
        b: blend(color.b),
        ..color
    }
}
#[derive(Debug, Clone)]
pub struct AlertLayout {
    pub title: RectF,
    pub text: Option<RectF>,
    pub confirm: RectF,
    pub cancel: Option<RectF>,
    pub height: f64,
}
impl AlertLayout {
    pub fn arrange(
        width: f64,
        top: f64,
        title_height: f64,
        text_height: Option<f64>,
        confirm_text_width: f64,
        cancel_text_width: Option<f64>,
    ) -> Self {
        let title = rect(22., top, width - 44., title_height);
        let mut y = title.bottom() + 2.;
        let text = text_height.map(|h| {
            let r = rect(22., y + 9., width - 44., h);
            y = r.bottom() + 2.;
            r
        });
        y += 14.;
        let full = width - 32.;
        let half = (full - 8.) / 2.;
        let fits = (ALERT_WIDTH - 32. - 8.) / 2. - 24.;
        let (confirm, cancel) =
            if cancel_text_width.is_some_and(|v| v <= fits) && confirm_text_width <= fits {
                (
                    rect(16. + half + 8., y, half, 28.),
                    Some(rect(16., y, half, 28.)),
                )
            } else {
                (
                    rect(16., y, full, 28.),
                    cancel_text_width.map(|_| rect(16., y + 36., full, 28.)),
                )
            };
        let height =
            (cancel.map_or(confirm.bottom(), |r| r.bottom().max(confirm.bottom())) + 16.).ceil();
        Self {
            title,
            text,
            confirm,
            cancel,
            height,
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct DialogLayout {
    pub header_height: f64,
    pub back: Option<RectF>,
    pub title: RectF,
    pub content: RectF,
    pub height: f64,
}
impl DialogLayout {
    pub fn arrange(
        width: f64,
        explicit_height: f64,
        content_height: f64,
        edge: bool,
        back: bool,
        close: bool,
        spacing: f64,
    ) -> Self {
        let header_height = if close { CONTROLS_HEIGHT } else { 44. };
        let line = (header_height - 32.) / 2.;
        let padding = if edge { 0. } else { 16. };
        let x = if close { 32. + spacing } else { 8. };
        let left = if back {
            x + 32. + spacing
        } else if close {
            x
        } else {
            16.
        };
        let height = if explicit_height > 0. {
            explicit_height
        } else {
            header_height + content_height + padding
        };
        Self {
            header_height,
            back: back.then(|| rect(x, line, 32., 32.)),
            title: rect(left, line, (width - 2. * left).max(0.), 32.),
            content: rect(
                padding,
                header_height,
                width - 2. * padding,
                (height - header_height - padding).max(0.),
            ),
            height,
        }
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        button::ButtonClicked,
        color_id::ColorId,
        color_provider::ColorProvider,
        header_button::HeaderButton,
        label::{Label, TextAlignment},
        theme::Theme,
        window_header::WindowHeader,
    };
    use gpui::{
        AnyView, AnyWindowHandle, App, Bounds, Context, Div, Entity, EventEmitter, FocusHandle,
        KeyDownEvent, KeyUpEvent, MouseButton, Render, Rgba, Role, Task, Window,
        WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div,
        prelude::*, px, size,
    };
    use std::{cell::Cell, rc::Rc};
    pub(in crate::ui) fn at(r: RectF) -> Div {
        div()
            .absolute()
            .left(px(r.x as f32))
            .top(px(r.y as f32))
            .w(px(r.width as f32))
            .h(px(r.height as f32))
    }
    pub(in crate::ui) fn options(
        size_hint: (f64, f64),
        parent: &Window,
        resizable: bool,
        appearance: WindowBackgroundAppearance,
    ) -> WindowOptions {
        let bounds = Bounds::centered_at(
            parent.bounds().center(),
            size(px(size_hint.0 as f32), px(size_hint.1.ceil() as f32)),
        );
        WindowOptions {
            kind: WindowKind::Dialog,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            is_minimizable: false,
            is_resizable: resizable,
            window_background: appearance,
            ..Default::default()
        }
    }
    pub(in crate::ui) fn close_window(w: &Window, cx: &mut App) {
        w.defer(cx, |w, _| w.remove_window());
    }
    pub(in crate::ui) type WinAction = Rc<dyn Fn(&mut Window, &mut App)>;
    #[derive(Default)]
    pub(in crate::ui) struct Session {
        pub(in crate::ui) handle: Option<AnyWindowHandle>,
        pub(in crate::ui) closed: bool,
    }
    impl Session {
        pub(in crate::ui) fn attach(&mut self, w: &Window) -> bool {
            if self.handle == Some(w.window_handle()) {
                false
            } else {
                self.handle = Some(w.window_handle());
                self.closed = false;
                true
            }
        }
        pub(in crate::ui) fn finish(&mut self, w: &Window, cx: &mut App) -> bool {
            if self.closed {
                return false;
            }
            self.closed = true;
            close_window(w, cx);
            true
        }
    }
    pub struct DialogButton {
        label: Label,
        primary: bool,
        destructive: bool,
        pressed: bool,
        enabled: bool,
        focus: FocusHandle,
        fill: bool,
    }
    impl EventEmitter<ButtonClicked> for DialogButton {}
    impl DialogButton {
        pub fn new(text: impl Into<String>, primary: bool, cx: &mut App) -> Self {
            let mut label = Label::new(text);
            label.set_text_alignment(TextAlignment::Center);
            label.set_vertically_centered(true);
            label.set_font_size(13.);
            Self {
                label,
                primary,
                destructive: false,
                pressed: false,
                enabled: true,
                focus: cx.focus_handle(),
                fill: false,
            }
        }
        pub fn set_text(&mut self, s: impl Into<String>) {
            self.label.set_text(s);
        }
        pub fn text(&self) -> &str {
            self.label.text()
        }
        pub fn set_primary(&mut self, v: bool) {
            self.primary = v;
        }
        pub fn set_destructive(&mut self, v: bool) {
            self.destructive = v;
        }
        pub fn set_enabled(&mut self, v: bool) {
            self.enabled = v;
            if !v {
                self.pressed = false;
            }
        }
        pub fn text_width(&self, w: &Window, cx: &App) -> f64 {
            self.label.size_hint(w, cx).width
        }
        pub fn size_hint(&self, w: &Window, cx: &App) -> crate::ui::geometry::SizeF {
            let mut s = self.label.size_hint(w, cx);
            s.width = (s.width + 2. * Theme::current(cx).large_spacing).max(64.);
            s.height = s.height.max(32.);
            s
        }
        pub fn focus_handle(&self) -> FocusHandle {
            self.focus.clone()
        }
    }
    impl Render for DialogButton {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let p = ColorProvider::current(cx);
            let pressed = self.pressed && self.enabled;
            let text = p.get(if self.destructive {
                ColorId::DialogButtonDestructiveText
            } else if self.primary {
                ColorId::DialogButtonProminentText
            } else {
                ColorId::AlertText
            });
            let mut bg = p.get(if self.destructive {
                ColorId::DialogButtonDestructiveBackground
            } else if self.primary {
                ColorId::Highlight
            } else if pressed {
                ColorId::DialogButtonBackgroundPressed
            } else {
                ColorId::DialogButtonBackground
            });
            if pressed && (self.primary || self.destructive) {
                bg = pressed_accent(bg, p.dark_mode());
            }
            let ring = if self.primary && !self.destructive {
                p.get(ColorId::Highlight).with_alpha(0.3)
            } else {
                p.get(ColorId::DialogButtonFocusRing)
            };
            let hint = self.size_hint(w, cx);
            let mut el = div()
                .id("dialog-button")
                .role(Role::Button)
                .aria_label(self.label.text().to_owned())
                .aria_disabled(!self.enabled)
                .relative()
                .rounded_full()
                .bg(Rgba::from(bg))
                .opacity(if self.enabled { 1. } else { 0.5 })
                .child(self.label.element_with_color(Some(text), w, cx).size_full());
            el = if self.fill {
                el.size_full()
            } else {
                el.w(px(hint.width as f32)).h(px(hint.height as f32))
            };
            if !self.enabled {
                return el;
            }
            let focus = self.focus.clone();
            el.track_focus(&self.focus)
                .tab_stop(true)
                .focus_visible(move |s| {
                    s.shadow(vec![gpui::BoxShadow {
                        color: Rgba::from(ring).into(),
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(3.),
                        inset: false,
                    }])
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, _, w, cx| {
                        focus.focus(w, cx);
                        s.pressed = true;
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        if std::mem::take(&mut s.pressed) {
                            cx.emit(ButtonClicked);
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        if std::mem::take(&mut s.pressed) {
                            cx.notify();
                        }
                    }),
                )
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.key == "space" && !e.keystroke.modifiers.modified() {
                        s.pressed = true;
                        cx.notify();
                        cx.stop_propagation();
                    }
                }))
                .on_key_up(cx.listener(|s, e: &KeyUpEvent, _, cx| {
                    if e.keystroke.key == "space" && std::mem::take(&mut s.pressed) {
                        cx.emit(ButtonClicked);
                        cx.notify();
                        cx.stop_propagation();
                    }
                }))
        }
    }
    pub struct AlertView {
        pub title: Label,
        pub text: Label,
        pub confirm: Entity<DialogButton>,
        pub cancel: Entity<DialogButton>,
        pub cancel_visible: bool,
        pub top_inset: f64,
    }
    impl AlertView {
        pub fn new(title: impl Into<String>, text: impl Into<String>, cx: &mut App) -> Self {
            let make = |text: String| {
                let mut l = Label::new(text);
                l.set_font_size(13.);
                l.set_fixed_line_height(16.);
                l.set_color(Some(ColorId::AlertText.into()));
                l.set_wrap(true);
                l
            };
            let mut title = make(title.into());
            title.set_weight(700);
            let mut button = |text, primary| {
                cx.new(|cx| {
                    let mut b = DialogButton::new(text, primary, cx);
                    b.fill = true;
                    b
                })
            };
            Self {
                title,
                text: make(text.into()),
                confirm: button(crate::ui::translation::tr("Confirm"), true),
                cancel: button(crate::ui::translation::tr("Cancel"), false),
                cancel_visible: true,
                top_inset: 19.,
            }
        }
        pub fn layout(&self, width: f64, w: &Window, cx: &App) -> AlertLayout {
            let inner = width - 44.;
            AlertLayout::arrange(
                width,
                self.top_inset,
                self.title.height_for_width(inner, w, cx),
                (!self.text.text().is_empty()).then(|| self.text.height_for_width(inner, w, cx)),
                self.confirm.read(cx).text_width(w, cx),
                self.cancel_visible
                    .then(|| self.cancel.read(cx).text_width(w, cx)),
            )
        }
        fn element(&self, w: &Window, cx: &App) -> Div {
            let layout = self.layout(ALERT_WIDTH, w, cx);
            let mut el = div()
                .relative()
                .w(px(ALERT_WIDTH as f32))
                .h(px(layout.height as f32))
                .child(at(layout.title).child(self.title.element(w, cx)))
                .child(at(layout.confirm).child(self.confirm.clone()));
            if let Some(r) = layout.text {
                el = el.child(at(r).child(self.text.element(w, cx)));
            }
            if let Some(r) = layout.cancel {
                el = el.child(at(r).child(self.cancel.clone()));
            }
            el
        }
    }
    impl Render for AlertView {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.element(w, cx)
        }
    }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    pub enum Decision {
        Accepted,
        Rejected,
    }
    pub struct ConfirmDialog {
        pub alert: AlertView,
        default_confirm: bool,
        default_cancel: bool,
        header: Entity<WindowHeader>,
        destructive: bool,
        session: Session,
        close_signal: Rc<Cell<Option<Decision>>>,
        pending_focus: bool,
        pub blur: bool,
    }
    impl EventEmitter<Decision> for ConfirmDialog {}
    impl ConfirmDialog {
        pub fn new(
            title: impl Into<String>,
            text: impl Into<String>,
            cx: &mut Context<Self>,
        ) -> Self {
            let alert = AlertView::new(title, text, cx);
            let signal = Rc::new(Cell::new(None));
            for (button, value) in [
                (&alert.confirm, Decision::Accepted),
                (&alert.cancel, Decision::Rejected),
            ] {
                cx.subscribe(button, move |s, _, _: &ButtonClicked, cx| {
                    s.close_signal.set(Some(value));
                    cx.notify();
                })
                .detach();
            }
            let weak = cx.weak_entity();
            let header = cx.new(|cx| {
                let mut h = WindowHeader::new(CONTROLS_HEIGHT, cx);
                h.set_close_only(true, cx);
                h.set_on_close_requested(move |w, cx| {
                    let _ = weak.update(cx, |d: &mut ConfirmDialog, cx| {
                        d.finish(Decision::Rejected, w, cx)
                    });
                });
                h
            });
            Self {
                alert,
                header,
                destructive: false,
                default_confirm: true,
                default_cancel: true,
                session: Session::default(),
                close_signal: signal,
                pending_focus: true,
                blur: false,
            }
        }
        pub fn set_title(&mut self, v: impl Into<String>) {
            self.alert.title.set_text(v);
        }
        pub fn set_text(&mut self, v: impl Into<String>) {
            self.alert.text.set_text(v);
        }
        pub fn set_confirm_text(&mut self, v: impl Into<String>, cx: &mut App) {
            self.default_confirm = false;
            self.alert.confirm.update(cx, |b, cx| {
                b.set_text(v);
                cx.notify();
            })
        }
        pub fn set_cancel_text(&mut self, v: impl Into<String>, cx: &mut App) {
            self.default_cancel = false;
            self.alert.cancel.update(cx, |b, cx| {
                b.set_text(v);
                cx.notify();
            })
        }
        pub fn set_destructive(&mut self, v: bool, cx: &mut App) {
            self.destructive = v;
            self.alert.confirm.update(cx, |b, cx| {
                b.set_destructive(v);
                cx.notify();
            })
        }
        pub fn set_cancel_visible(&mut self, v: bool) {
            self.alert.cancel_visible = v;
            self.alert.top_inset = if v { 19. } else { CONTROLS_HEIGHT };
        }
        fn finish(&mut self, v: Decision, w: &mut Window, cx: &mut Context<Self>) {
            if self.session.finish(w, cx) {
                cx.emit(v);
            }
        }
        pub fn show(
            entity: Entity<Self>,
            parent: &Window,
            cx: &mut App,
        ) -> Task<gpui::Result<WindowHandle<Self>>> {
            let s = entity.read(cx);
            // Re-showing a confirmation replaces the old dialog, as unique_ptr
            // assignment did upstream. Do not leave two windows sharing a root.
            if !s.session.closed
                && let Some(old) = s.session.handle
            {
                let _ = old.update(cx, |_, w, cx| close_window(w, cx));
            }
            let s = entity.read(cx);
            let size = (ALERT_WIDTH, s.alert.layout(ALERT_WIDTH, parent, cx).height);
            let bg = if s.blur {
                WindowBackgroundAppearance::Blurred
            } else {
                WindowBackgroundAppearance::Opaque
            };
            cx.open_window(options(size, parent, false, bg), move |_, _| entity)
        }
    }
    impl Render for ConfirmDialog {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if self.session.attach(w) {
                self.pending_focus = true;
                let weak = cx.weak_entity();
                w.on_window_should_close(cx, move |w, cx| {
                    let _ = weak.update(cx, |s, cx| s.finish(Decision::Rejected, w, cx));
                    false
                });
            }
            if let Some(v) = self.close_signal.take() {
                self.finish(v, w, cx);
            }
            // Do not overwrite the caller's explicit text when the session
            // language changes. The host notifies this view after refresh.
            for (enabled, button, source) in [
                (self.default_cancel, &self.alert.cancel, "Cancel"),
                (self.default_confirm, &self.alert.confirm, "Confirm"),
            ] {
                if enabled {
                    let translated = crate::ui::translation::tr(source);
                    if translated != button.read(cx).text() {
                        button.update(cx, |b, cx| {
                            b.set_text(translated);
                            cx.notify();
                        });
                    }
                }
            }
            if self.pending_focus {
                let b = if self.destructive && self.alert.cancel_visible {
                    &self.alert.cancel
                } else {
                    &self.alert.confirm
                };
                b.read(cx).focus_handle().focus(w, cx);
                self.pending_focus = false;
            }
            w.set_window_title(self.alert.title.text());
            let layout = self.alert.layout(ALERT_WIDTH, w, cx);
            let target = size(px(ALERT_WIDTH as f32), px(layout.height as f32));
            if w.viewport_size() != target {
                w.resize(target);
            }
            let bg = ColorProvider::current(cx).get(ColorId::AlertBackground);
            let bg = if self.blur { bg.with_alpha(0.8) } else { bg };
            let mut el = div()
                .size_full()
                .relative()
                .bg(Rgba::from(bg))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers.modified() {
                        return;
                    }
                    let value = match e.keystroke.key.as_str() {
                        "escape" => Decision::Rejected,
                        "enter" | "return" | "kp_enter" => Decision::Accepted,
                        _ => return,
                    };
                    s.finish(value, w, cx);
                    cx.stop_propagation();
                }))
                .child(self.alert.element(w, cx));
            if !self.alert.cancel_visible {
                el = el.child(
                    at(rect(0., 0., ALERT_WIDTH, CONTROLS_HEIGHT)).child(self.header.clone()),
                );
            }
            el
        }
    }
    pub struct DialogWindow {
        title: Label,
        header: Entity<WindowHeader>,
        back: Entity<HeaderButton>,
        width: f64,
        height: f64,
        back_visible: bool,
        close_visible: bool,
        edge: bool,
        content: Option<AnyView>,
        measure: Box<dyn Fn(f64, &Window, &App) -> f64>,
        session: Session,
        pub on_back: Option<WinAction>,
        pub on_closed: Option<WinAction>,
    }
    impl DialogWindow {
        pub fn new(title: impl Into<String>, width: f64, cx: &mut Context<Self>) -> Self {
            let mut title = Label::new(title);
            title.set_font_size(12.);
            title.set_text_alignment(TextAlignment::Center);
            title.set_vertically_centered(true);
            let weak = cx.weak_entity();
            let header = cx.new(|cx| {
                let mut h = WindowHeader::new(CONTROLS_HEIGHT, cx);
                h.set_close_only(true, cx);
                h.set_on_close_requested(move |w, cx| {
                    let _ = weak.update(cx, |s: &mut DialogWindow, cx| s.close(w, cx));
                });
                h
            });
            let weak = cx.weak_entity();
            let back = cx.new(|_| {
                let mut b = HeaderButton::new("", 32.);
                b.set_glyph("chevron-left", 16.);
                b.on_clicked = Some(Rc::new(move |w, cx| {
                    if let Some(owner) = weak.upgrade() {
                        let cb = owner.read(cx).on_back.clone();
                        if let Some(cb) = cb {
                            cb(w, cx);
                        }
                    }
                }));
                b
            });
            Self {
                title,
                header,
                back,
                width,
                height: 0.,
                back_visible: false,
                close_visible: true,
                edge: false,
                content: None,
                measure: Box::new(|_, _, _| 0.),
                session: Session::default(),
                on_back: None,
                on_closed: None,
            }
        }
        pub fn set_title(&mut self, v: impl Into<String>) {
            self.title.set_text(v);
        }
        pub fn set_content_view(
            &mut self,
            view: AnyView,
            measure: impl Fn(f64, &Window, &App) -> f64 + 'static,
        ) {
            self.content = Some(view);
            self.measure = Box::new(measure);
        }
        pub fn set_back_visible(&mut self, v: bool) {
            self.back_visible = v;
        }
        pub fn set_close_visible(&mut self, v: bool, cx: &mut App) {
            self.close_visible = v;
            self.header.update(cx, |h, cx| {
                h.set_close_visible(v, cx);
                cx.notify();
            });
        }
        pub fn set_height(&mut self, v: f64) {
            self.height = v;
        }
        pub fn set_edge_to_edge(&mut self, v: bool) {
            self.edge = v;
        }
        pub fn close(&mut self, w: &mut Window, cx: &mut App) {
            if self.session.finish(w, cx)
                && let Some(f) = &self.on_closed
            {
                f(w, cx);
            }
        }
        fn layout(&self, width: f64, w: &Window, cx: &App) -> DialogLayout {
            DialogLayout::arrange(
                width,
                self.height,
                (self.measure)(width - if self.edge { 0. } else { 32. }, w, cx),
                self.edge,
                self.back_visible,
                self.close_visible,
                Theme::current(cx).small_spacing,
            )
        }
        pub fn show(
            entity: Entity<Self>,
            parent: &Window,
            cx: &mut App,
        ) -> Task<gpui::Result<WindowHandle<Self>>> {
            let s = entity.read(cx);
            if !s.session.closed
                && let Some(old) = s.session.handle.and_then(|v| v.downcast::<Self>())
                && old.update(cx, |_, w, _| w.activate_window()).is_ok()
            {
                return Task::ready(Ok(old));
            }
            let s = entity.read(cx);
            let size = (s.width, s.layout(s.width, parent, cx).height);
            cx.open_window(
                options(size, parent, true, WindowBackgroundAppearance::Opaque),
                move |_, _| entity,
            )
        }
    }
    impl Render for DialogWindow {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if self.session.attach(w) {
                let weak = cx.weak_entity();
                w.on_window_should_close(cx, move |w, cx| {
                    let _ = weak.update(cx, |s, cx| s.close(w, cx));
                    false
                });
            }
            w.set_window_title(self.title.text());
            let width = f64::from(w.viewport_size().width);
            let layout = self.layout(width, w, cx);
            if f64::from(w.viewport_size().height) != layout.height.ceil() {
                w.resize(size(px(width as f32), px(layout.height.ceil() as f32)));
            }
            let mut el = div()
                .size_full()
                .relative()
                .bg(Rgba::from(Theme::current(cx).background))
                .child(at(rect(0., 0., width, layout.header_height)).child(self.header.clone()))
                .child(at(layout.title).child(self.title.element(w, cx).size_full()));
            if let Some(r) = layout.back {
                el = el.child(at(r).child(self.back.clone()));
            }
            if let Some(content) = &self.content {
                el = el.child(at(layout.content).child(content.clone()));
            }
            el
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::{AlertView, ConfirmDialog, Decision, DialogButton, DialogWindow};
#[cfg(feature = "gpui-fast")]
pub(in crate::ui) use native::{Session, WinAction, at, options};
