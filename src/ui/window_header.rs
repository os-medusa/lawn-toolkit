// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! A client-side title bar. The native compositor moves and zooms the window;
//! install a close-request handler before embedding in a multi-window app.
//! As upstream, with no handler a regular window's close action quits the app.
use super::{
    geometry::SizeF,
    header_button::{HeaderButton, native::Click},
    theme::Theme,
    window_controls as controls,
};
use gpui::{AnyView, App, Context, Entity, MouseButton, Render, Window, div, prelude::*, px};
use std::rc::Rc;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowLayout {
    pub x: f64,
    pub top: f64,
    pub size: f64,
    pub width: f64,
    pub spacing: f64,
    pub leading_inset: f64,
}
impl RowLayout {
    fn new(
        height: f64,
        margin: f64,
        centered: bool,
        button_size: f64,
        close_only: bool,
        colored: bool,
        n: usize,
    ) -> Self {
        let size = if close_only || colored {
            controls::BUTTON
        } else {
            button_size
        };
        let inset = (32. - size) / 2.;
        let spacing = if colored {
            controls::COLORED_SPACING
        } else {
            controls::SPACING
        };
        let (x, top) = if close_only {
            (controls::DIALOG_CLOSE_INSET, controls::DIALOG_CLOSE_INSET)
        } else {
            (
                (margin + 0.5).floor() + inset,
                if centered {
                    ((height - size) / 2.).floor()
                } else {
                    margin + inset
                },
            )
        };
        let width = n as f64 * size + n.saturating_sub(1) as f64 * spacing;
        Self {
            x,
            top,
            size,
            width,
            spacing,
            leading_inset: x + width + spacing,
        }
    }
}
pub struct WindowHeader {
    height: f64,
    margin: f64,
    centered: bool,
    button_size: f64,
    content_under_buttons: bool,
    close_only: bool,
    popup: bool,
    close_request: Option<Click>,
    content: Option<AnyView>,
    buttons: [Entity<HeaderButton>; 3],
    leading_inset: f64,
    buttons_top: f64,
    watched_bounds: Option<gpui::Subscription>,
}
impl WindowHeader {
    pub fn new(height: f64, cx: &mut Context<Self>) -> Self {
        let buttons = ["close", "minimize", "maximize"].map(|name| {
            cx.new(|_| {
                let mut b = HeaderButton::new(name, controls::BUTTON);
                b.set_window_control(true);
                b.set_in_window_header(true);
                b.maximize_artwork = name == "maximize";
                b
            })
        });
        // Close is deferred to the header's handler. Other controls operate
        // directly on the GPUI window on the click event.
        let weak = cx.weak_entity();
        buttons[0].update(cx, |b, _| {
            b.on_clicked = Some(Rc::new(move |w, cx| {
                if let Some(view) = weak.upgrade() {
                    let header: &WindowHeader = view.read(cx);
                    let cb = header.close_request.clone();
                    let popup = header.popup;
                    if let Some(cb) = cb {
                        cb(w, cx);
                    } else if !popup {
                        cx.quit();
                    }
                }
            }));
        });
        buttons[1].update(cx, |b, _| {
            b.on_clicked = Some(Rc::new(|w, _| w.minimize_window()));
        });
        buttons[2].update(cx, |b, _| {
            b.on_clicked = Some(Rc::new(|w, _| w.zoom_window()));
        });
        Self {
            height,
            margin: 4.,
            centered: false,
            button_size: controls::BUTTON,
            content_under_buttons: false,
            close_only: false,
            popup: false,
            close_request: None,
            content: None,
            buttons,
            leading_inset: 0.,
            buttons_top: 0.,
            watched_bounds: None,
        }
    }
    pub fn set_on_close_requested(&mut self, f: impl Fn(&mut Window, &mut App) + 'static) {
        self.close_request = Some(Rc::new(f));
    }
    pub fn clear_on_close_requested(&mut self) {
        self.close_request = None;
    }
    pub fn set_popup(&mut self, popup: bool) {
        self.popup = popup;
    }
    pub fn set_content_view(&mut self, view: Option<AnyView>) {
        self.content = view;
    }
    pub fn content_view(&self) -> Option<&AnyView> {
        self.content.as_ref()
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: 0.,
            height: self.height,
        }
    }
    pub fn set_minimize_visible(&mut self, v: bool, cx: &mut App) {
        self.buttons[1].update(cx, |b, cx| {
            b.set_visible(v);
            cx.notify()
        });
    }
    pub fn set_maximize_visible(&mut self, v: bool, cx: &mut App) {
        self.buttons[2].update(cx, |b, cx| {
            b.set_visible(v);
            cx.notify()
        });
    }
    pub fn set_close_visible(&mut self, v: bool, cx: &mut App) {
        self.buttons[0].update(cx, |b, cx| {
            b.set_visible(v);
            cx.notify()
        });
    }
    pub fn set_minimize_enabled(&mut self, v: bool, cx: &mut App) {
        self.buttons[1].update(cx, |b, cx| {
            b.set_enabled(v);
            cx.notify()
        });
    }
    pub fn set_maximize_enabled(&mut self, v: bool, cx: &mut App) {
        self.buttons[2].update(cx, |b, cx| {
            b.set_enabled(v);
            cx.notify()
        });
    }
    pub fn set_close_only(&mut self, v: bool, cx: &mut App) {
        if self.close_only == v {
            return;
        }
        self.close_only = v;
        self.buttons[0].update(cx, |b, cx| {
            b.set_artwork(if v { "dialog-close" } else { "close" });
            cx.notify();
        });
        self.set_minimize_visible(!v, cx);
        self.set_maximize_visible(!v, cx);
        self.set_maximize_enabled(!v, cx);
    }
    pub fn set_button_margin(&mut self, v: f64) {
        self.margin = v;
    }
    pub fn set_buttons_centered(&mut self, v: bool) {
        self.centered = v;
    }
    pub fn set_button_size(&mut self, v: f64) {
        self.button_size = v;
    }
    pub fn set_content_under_buttons(&mut self, v: bool) {
        self.content_under_buttons = v;
    }
    pub fn set_header_dark_mode(&mut self, mode: Option<bool>, cx: &mut App) {
        for b in &self.buttons {
            b.update(cx, |b, cx| {
                b.set_header_dark_mode(mode);
                cx.notify();
            });
        }
    }
    pub fn leading_inset(&self) -> f64 {
        self.leading_inset
    }
    pub fn buttons_top(&self) -> f64 {
        self.buttons_top
    }
    pub fn toggle_maximized(&self, w: &Window, cx: &App) {
        if !w.is_fullscreen() && self.buttons[2].read(cx).is_enabled() {
            w.zoom_window();
        }
    }
    pub fn row_layout(&self, cx: &App) -> RowLayout {
        let count = self
            .buttons
            .iter()
            .filter(|b| b.read(cx).is_visible())
            .count();
        RowLayout::new(
            self.height,
            self.margin,
            self.centered,
            self.button_size,
            self.close_only,
            Theme::current(cx).colored_window_controls,
            count,
        )
    }
}
impl Render for WindowHeader {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.watched_bounds.is_none() {
            self.watched_bounds =
                Some(cx.observe_window_bounds(w, |s, _, cx| {
                    s.buttons[2].update(cx, |_, cx| cx.notify())
                }));
        }
        let row = self.row_layout(cx);
        self.leading_inset = row.leading_inset;
        self.buttons_top = row.top;
        let mut el = div()
            .relative()
            .w_full()
            .flex_shrink_0()
            .h(px(self.height as f32))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &gpui::MouseDownEvent, w, cx| {
                    if !w.is_fullscreen() {
                        if e.click_count == 2 {
                            s.toggle_maximized(w, cx)
                        } else {
                            w.start_window_move();
                        }
                    }
                }),
            );
        if let Some(content) = &self.content {
            let left = if self.content_under_buttons {
                0.
            } else {
                row.leading_inset
            };
            el = el.child(
                div()
                    .absolute()
                    .left(px(left as f32))
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .child(content.clone()),
            );
        }
        let mut zone = div()
            .id("window-controls-zone")
            .absolute()
            .left(px(row.x as f32))
            .top(px(row.top as f32))
            .w(px(row.width as f32))
            .h(px(row.size as f32))
            .flex()
            .gap(px(row.spacing as f32))
            .on_hover(cx.listener(|s, hovered, _, cx| {
                for b in &s.buttons {
                    b.update(cx, |b, cx| {
                        b.set_group_hovered(*hovered);
                        cx.notify();
                    });
                }
            }));
        for b in &self.buttons {
            if !b.read(cx).is_visible() {
                continue;
            }
            if b.read(cx).size_hint().width != row.size {
                b.update(cx, |b, cx| {
                    b.set_layout_size(row.size);
                    cx.notify();
                });
            }
            zone = zone.child(b.clone());
        }
        el.child(zone)
    }
}
