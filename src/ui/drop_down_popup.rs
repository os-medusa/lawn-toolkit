// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! A retained GPUI view in the toolkit's opaque fallback surface. GPUI Fast
//! presents the deferred element in a platform popup where available.
use super::theme::Theme;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};
pub type Measure = Rc<dyn Fn(&Window, &App) -> Size<Pixels>>;
#[derive(Default)]
pub struct DropDownPopup {
    content: Option<AnyView>,
    content_focus: Option<FocusHandle>,
    focus: Option<FocusHandle>,
    previous: Option<FocusHandle>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    place: Option<(Bounds<Pixels>, f32)>,
    measure: Option<Measure>,
    pub on_closed: Option<Rc<dyn Fn()>>,
}
impl DropDownPopup {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn content_view(&self) -> Option<&AnyView> {
        self.content.as_ref()
    }
    pub fn set_content<T: Render + 'static>(&mut self, content: Entity<T>) {
        self.content = Some(content.into());
        self.content_focus = None;
    }
    pub fn set_focusable_content<T: Focusable + Render + 'static>(
        &mut self,
        content: Entity<T>,
        cx: &App,
    ) {
        let focus = content.focus_handle(cx);
        self.set_content(content);
        self.content_focus = Some(focus);
    }
    /// Optional equivalent of an upstream content view's sizeHint and
    /// heightForWidth. By default GPUI measures the child's natural size.
    pub fn set_measure(&mut self, measure: Option<Measure>) {
        self.measure = measure;
    }
    pub fn surface_bounds(&self) -> Option<Bounds<Pixels>> {
        self.is_open().then(|| self.bounds.get())
    }
    pub fn is_open(&self) -> bool {
        self.place.is_some()
    }
    pub fn popup_for(
        &mut self,
        r: Bounds<Pixels>,
        gap: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close(w, cx);
        self.previous = w.focused(cx);
        let focus = self.focus.get_or_insert_with(|| cx.focus_handle());
        self.content_focus.as_ref().unwrap_or(focus).focus(w, cx);
        self.place = Some((r, gap));
        cx.notify();
    }
    pub fn update_size(&self, cx: &mut Context<Self>) {
        if self.is_open() {
            cx.notify()
        }
    }
    pub fn close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.place.take().is_none() {
            return;
        }
        if self
            .focus
            .as_ref()
            .is_some_and(|h| h.contains_focused(w, cx))
            || self.content_focus.as_ref().is_some_and(|h| h.is_focused(w))
        {
            if let Some(p) = self.previous.take() {
                p.focus(w, cx)
            } else {
                w.blur(cx)
            }
        }
        if let Some(f) = &self.on_closed {
            f()
        }
        cx.notify();
    }
}
impl Render for DropDownPopup {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((r, gap)) = self.place else {
            return div().absolute().into_any_element();
        };
        let theme = Theme::current(cx);
        let mut body = div()
            .id("drop-down-popup")
            .occlude()
            .rounded(px(theme.window_radius as f32))
            .bg(Rgba::from(theme.second_background))
            .track_focus(self.focus.as_ref().unwrap())
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && e.keystroke.modifiers == Modifiers::default() {
                    this.close(w, cx);
                    cx.stop_propagation()
                }
            }))
            .on_mouse_down_out(cx.listener(|this, _, w, cx| {
                this.close(w, cx);
                cx.stop_propagation()
            }));
        if let Some(measure) = &self.measure {
            let s = measure(w, cx);
            body = body.w(s.width.ceil()).h(s.height.ceil());
        }
        if let Some(content) = &self.content {
            body = body.child(content.clone());
        }
        let target = anchor_rect(r, gap);
        let bounds = self.bounds.clone();
        let measured = div()
            .on_children_prepainted(move |children, _, _| {
                if let Some(first) = children.first() {
                    bounds.set(*first);
                }
            })
            .child(body);
        div()
            .absolute()
            .child(
                deferred(
                    anchored()
                        .attach(target, Anchor::BottomLeft)
                        .child(measured),
                )
                .with_priority(2)
                .beyond_window(),
            )
            .into_any_element()
    }
}

/// Gap belongs to both sides of the integer-pixel anchor rectangle, so an
/// attached popup flipped above the control still leaves exactly that gap.
pub(crate) fn anchor_rect(r: Bounds<Pixels>, gap: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(r.origin.x.round(), r.origin.y.round() - px(gap)),
        size(r.size.width.ceil(), r.size.height.ceil() + px(2. * gap)),
    )
}
