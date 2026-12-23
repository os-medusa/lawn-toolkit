// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The implementation and tests in Cutefish use 280 (not the stale header's
//! 300). The link alone is clickable; repeated show raises the existing window.
use super::geometry::{RectF, SizeF};
pub const WIDTH: f64 = 280.;
#[derive(Debug, Clone, PartialEq)]
pub struct AboutLayout {
    pub icon: RectF,
    pub name: RectF,
    pub description: RectF,
    pub link: RectF,
    pub height: f64,
}
impl AboutLayout {
    pub fn arrange(width: f64, name_height: f64, desc_height: f64, link: SizeF) -> Self {
        let place = |y: f64, w: f64, h: f64| RectF {
            x: ((width - w) / 2.).round(),
            y,
            width: w,
            height: h,
        };
        let icon = place(42. + 40., 112., 112.);
        let name = place(icon.bottom() + 20., width, name_height);
        let description = place(name.bottom() + 8., width.min(200.), desc_height);
        let link = place(
            description.bottom() + 20.,
            link.width.min(width),
            link.height,
        );
        let height = (link.bottom() + 40.).ceil();
        Self {
            icon,
            name,
            description,
            link,
            height,
        }
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        color_id::ColorId,
        color_mixer::with_alpha,
        dialog_window::{Session, WinAction, at, options},
        icon::theme_icon,
        label::{Label, Span, TextAlignment},
        theme::Theme,
        window_header::WindowHeader,
    };
    use gpui::{
        App, Context, Entity, FocusHandle, KeyDownEvent, Render, Rgba, Task, Window,
        WindowBackgroundAppearance, WindowHandle, div, prelude::*,
    };
    use std::rc::Rc;
    pub struct AboutDialog {
        header: Entity<WindowHeader>,
        name: Label,
        description: Label,
        link_label: Label,
        link: String,
        icon: String,
        focus: FocusHandle,
        session: Session,
        pub on_closed: Option<WinAction>,
        pub on_link_activated: Option<Rc<dyn Fn(&str, &mut Window, &mut App)>>,
    }
    impl AboutDialog {
        pub fn new(cx: &mut Context<Self>) -> Self {
            let weak = cx.weak_entity();
            let header = cx.new(|cx| {
                let mut h = WindowHeader::new(42., cx);
                h.set_close_only(true, cx);
                h.set_on_close_requested(move |w, cx| {
                    let _ = weak.update(cx, |s: &mut AboutDialog, cx| s.close(w, cx));
                });
                h
            });
            let mut name = Label::new("");
            name.set_font_size(22.);
            name.set_weight(700);
            name.set_text_alignment(TextAlignment::Center);
            let mut description = Label::new("");
            description.set_font_size(12.);
            description.set_color(Some(with_alpha(ColorId::Text, 0.7)));
            description.set_text_alignment(TextAlignment::Center);
            description.set_wrap(true);
            let mut s = Self {
                header,
                name,
                description,
                link_label: Label::new(""),
                link: String::new(),
                icon: String::new(),
                focus: cx.focus_handle(),
                session: Session::default(),
                on_closed: None,
                on_link_activated: None,
            };
            s.set_link("https://cutefish.org");
            s
        }
        pub fn set_name(&mut self, v: impl Into<String>) {
            self.name.set_text(v);
        }
        pub fn set_description(&mut self, v: impl Into<String>) {
            self.description.set_text(v);
        }
        pub fn set_icon_source(&mut self, v: impl Into<String>) {
            self.icon = v.into();
        }
        pub fn set_link(&mut self, v: impl Into<String>) {
            self.link = v.into();
            self.link_label.set_spans(vec![Span {
                text: self.link.clone(),
                underline: true,
                color: Some(ColorId::Highlight.into()),
                link: self.link.clone(),
                ..Default::default()
            }]);
        }
        pub fn layout(&self, width: f64, w: &Window, cx: &App) -> AboutLayout {
            AboutLayout::arrange(
                width,
                self.name.size_hint(w, cx).height,
                self.description.height_for_width(width.min(200.), w, cx),
                self.link_label.size_hint(w, cx),
            )
        }
        pub fn close(&mut self, w: &mut Window, cx: &mut App) {
            if self.session.finish(w, cx)
                && let Some(cb) = &self.on_closed
            {
                cb(w, cx);
            }
        }
        pub fn is_shown(&self) -> bool {
            !self.session.closed && self.session.handle.is_some()
        }
        pub fn show(
            entity: Entity<Self>,
            parent: &Window,
            cx: &mut App,
        ) -> Task<gpui::Result<WindowHandle<Self>>> {
            if let Some(handle) = entity
                .read(cx)
                .session
                .handle
                .filter(|_| entity.read(cx).is_shown())
                .and_then(|h| h.downcast::<Self>())
                && handle.update(cx, |_, w, _| w.activate_window()).is_ok()
            {
                return Task::ready(Ok(handle));
            }
            let layout = entity.read(cx).layout(WIDTH, parent, cx);
            cx.open_window(
                options(
                    (WIDTH, layout.height),
                    parent,
                    false,
                    WindowBackgroundAppearance::Opaque,
                ),
                move |_, _| entity,
            )
        }
    }
    impl Render for AboutDialog {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if self.session.attach(w) {
                let weak = cx.weak_entity();
                w.on_window_should_close(cx, move |w, cx| {
                    let _ = weak.update(cx, |s, cx| s.close(w, cx));
                    false
                });
                self.focus.focus(w, cx);
            }
            let r = self.layout(WIDTH, w, cx);
            div()
                .id("about-dialog")
                .track_focus(&self.focus)
                .relative()
                .size_full()
                .bg(Rgba::from(Theme::current(cx).background))
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                    if !e.keystroke.modifiers.modified() && e.keystroke.key == "escape" {
                        s.close(w, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(
                    at(RectF {
                        x: 0.,
                        y: 0.,
                        width: WIDTH,
                        height: 42.,
                    })
                    .child(self.header.clone()),
                )
                .child(at(r.icon).child(theme_icon(&self.icon, 112., w, cx)))
                .child(at(r.name).child(self.name.element(w, cx)))
                .child(at(r.description).child(self.description.element(w, cx)))
                .child(
                    at(r.link)
                        .id("about-link")
                        .cursor_pointer()
                        .role(gpui::Role::Link)
                        .aria_label(self.link.clone())
                        .child(self.link_label.element(w, cx))
                        .on_click(cx.listener(|s, _, w, cx| {
                            if let Some(f) = &s.on_link_activated {
                                f(&s.link, w, cx);
                            } else {
                                cx.open_url(&s.link);
                            }
                        })),
                )
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::AboutDialog;
