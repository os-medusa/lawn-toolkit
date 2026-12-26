// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! A retained GPUI view in the toolkit's opaque fallback surface. GPUI Fast
//! presents the deferred element in a platform popup where available.
use super::{
    popup_host::{PopupAttachment, PopupFocus, PopupScope, deferred_popup},
    theme::Theme,
};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};
pub type Measure = Rc<dyn Fn(&Window, &App) -> Size<Pixels>>;
#[derive(Default)]
pub struct DropDownPopup {
    content: Option<AnyView>,
    content_focus: Option<FocusHandle>,
    focus: PopupFocus,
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
        // An already-open retained popup can follow a moved anchor without
        // briefly restoring and retaking focus, or emitting a false close.
        if self.place.is_some() {
            self.focus
                .update_content(self.content_focus.as_ref(), w, cx);
            self.place = Some((r, gap));
            // An explicit opening/repositioning request also asks to measure
            // retained content again. Even the same callback and anchor may
            // now yield a different natural size. Notify exactly once without
            // restoring/reacquiring focus or emitting a false close.
            cx.notify();
            return;
        }
        self.focus.acquire(self.content_focus.as_ref(), w, cx);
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
        self.focus.release(true, w, cx);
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
            .track_focus(self.focus.handle())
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
            .child(deferred_popup(
                measured,
                PopupAttachment::Below(r, gap),
                px(0.),
                PopupScope::BeyondWindow,
                cx,
            ))
            .into_any_element()
    }
}
