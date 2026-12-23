// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Nine-point sidebar edge. The host owns the width: apply Resized to the
//! current layout and persist Finished. A double click finishes at the default.
pub const WIDTH: f64 = 9.;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SidebarResize {
    Resized(f64),
    Finished(f64),
}
pub struct SidebarDivider {
    minimum: f64,
    maximum: f64,
    default: f64,
    width: f64,
    drag: Option<(f64, f64)>,
}
impl SidebarDivider {
    pub fn new(minimum: f64, maximum: f64, default: f64) -> Self {
        Self {
            minimum,
            maximum,
            default,
            width: default,
            drag: None,
        }
    }
    pub fn minimum_width(&self) -> f64 {
        self.minimum
    }
    pub fn maximum_width(&self) -> f64 {
        self.maximum
    }
    pub fn default_width(&self) -> f64 {
        self.default
    }
    pub fn set_sidebar_width(&mut self, width: f64) {
        self.width = width;
    }
    pub fn sidebar_width(&self) -> f64 {
        self.width
    }
    pub fn pointer_press(
        &mut self,
        left: bool,
        click_count: usize,
        window_x: f64,
    ) -> Option<SidebarResize> {
        if !left {
            return None;
        }
        if click_count == 2 {
            self.drag = None;
            return Some(SidebarResize::Finished(self.default));
        }
        self.drag = Some((self.width, window_x));
        None
    }
    fn clamped_at(&self, x: f64) -> Option<f64> {
        let (start_width, start_x) = self.drag?;
        Some(
            (start_width + x - start_x)
                .round()
                .clamp(self.minimum, self.maximum),
        )
    }
    pub fn pointer_move(&self, window_x: f64) -> Option<SidebarResize> {
        self.clamped_at(window_x).map(SidebarResize::Resized)
    }
    pub fn pointer_release(&mut self, window_x: f64) -> Option<SidebarResize> {
        let w = self.clamped_at(window_x)?;
        self.drag = None;
        Some(SidebarResize::Finished(w))
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{
        Context, CursorStyle, EventEmitter, HitboxBehavior, MouseButton, MouseDownEvent,
        MouseMoveEvent, MouseUpEvent, Render, Window, canvas, prelude::*, px,
    };
    impl EventEmitter<SidebarResize> for SidebarDivider {}
    impl Render for SidebarDivider {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let weak = cx.weak_entity();
            canvas(
                |b, w, _| w.insert_hitbox(b, HitboxBehavior::Normal),
                move |_, hit, w, _| {
                    w.set_cursor_style(CursorStyle::ResizeLeftRight, &hit);
                    let view = weak.clone();
                    w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                        if !phase.bubble() || e.button != MouseButton::Left || !hit.is_hovered(w) {
                            return;
                        }
                        let _ = view.update(cx, |s, cx| {
                            if let Some(event) =
                                s.pointer_press(true, e.click_count, f64::from(e.position.x))
                            {
                                cx.emit(event);
                            } else {
                                w.capture_pointer(hit.id);
                            }
                            cx.stop_propagation();
                        });
                    });
                    let view = weak.clone();
                    w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                        if phase.capture() {
                            let _ = view.update(cx, |s, cx| {
                                if let Some(event) = s.pointer_move(f64::from(e.position.x)) {
                                    cx.emit(event);
                                    cx.stop_propagation();
                                }
                            });
                        }
                    });
                    w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                        if phase.capture() {
                            let _ = weak.update(cx, |s, cx| {
                                if let Some(event) = s.pointer_release(f64::from(e.position.x)) {
                                    w.release_pointer();
                                    cx.emit(event);
                                    cx.stop_propagation();
                                }
                            });
                        }
                    });
                },
            )
            .w(px(WIDTH as f32))
            .h_full()
            .flex_shrink_0()
        }
    }
}
