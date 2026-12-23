// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::*;
use crate::ui::{
    event::{self, FocusReason, GestureEvent, KeyEvent, PointerDevice, PointerEvent, ScrollEvent},
    painter::Unsupported,
    touch::PinchSequence,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, WeakEntity, Window, div,
    prelude::*, px,
};
use std::{
    cell::{Cell, Ref, RefCell},
    rc::{Rc, Weak},
    sync::atomic::{AtomicU64, Ordering},
};
#[path = "view_text.rs"]
mod view_text;
#[path = "view_touch.rs"]
mod view_touch;
static MEASURE: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Debug, PartialEq)]
pub enum ViewEvent {
    PointerPress(PointerEvent),
    PointerRelease(PointerEvent),
    PointerMove(PointerEvent),
    HoverChanged(bool),
    FocusIn(FocusReason),
    FocusOut,
    KeyPress(KeyEvent),
    KeyRelease(KeyEvent),
    Scroll(ScrollEvent),
    Gesture(GestureEvent),
}
type Handler = Rc<dyn Fn(&ViewEvent, &mut Window, &mut App) -> bool>;
// The upward link points to the SAME property storage the entity renders.
// No duplicate tree, layout or hit-test objects. Reading an ancestor is safe
// even when code is currently updating it through GPUI.
struct Link {
    props: RefCell<ViewProperties>,
    owner: WeakEntity<View>,
    parent: RefCell<Option<Weak<Link>>>,
    stamp: Cell<u64>,
}
impl Link {
    fn parent(&self) -> Option<Rc<Link>> {
        self.parent.borrow().as_ref()?.upgrade()
    }
}
pub struct View {
    link: Rc<Link>,
    children: Vec<Entity<View>>,
    body: Option<AnyView>,
    focus: FocusHandle,
    focus_reason: Cell<FocusReason>,
    wanted_focus: Cell<Option<FocusReason>>,
    focus_subscriptions: Option<(gpui::Subscription, gpui::Subscription)>,
    hovered: bool,
    handler: Option<Handler>,
    text_client: Option<view_text::Binding>,
    pinch: PinchSequence,
}
impl EventEmitter<ViewEvent> for View {}
impl Focusable for View {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl View {
    pub fn new(name: impl Into<String>, cx: &mut Context<Self>) -> Self {
        Self {
            link: Rc::new(Link {
                props: RefCell::new(ViewProperties {
                    name: name.into(),
                    ..Default::default()
                }),
                owner: cx.weak_entity(),
                parent: RefCell::new(None),
                stamp: Cell::new(1),
            }),
            children: vec![],
            body: None,
            focus: cx.focus_handle(),
            focus_reason: Cell::new(FocusReason::Other),
            wanted_focus: Cell::new(None),
            focus_subscriptions: None,
            hovered: false,
            handler: None,
            text_client: None,
            pinch: Default::default(),
        }
    }
    pub fn properties(&self) -> Ref<'_, ViewProperties> {
        self.link.props.borrow()
    }
    pub fn body(&self) -> Option<AnyView> {
        self.body.clone()
    }
    pub fn children(&self) -> &[Entity<View>] {
        &self.children
    }
    pub fn parent(&self) -> Option<Entity<View>> {
        self.link.parent()?.owner.upgrade()
    }
    pub fn set_body<T: Render>(&mut self, entity: Entity<T>, cx: &mut Context<Self>) {
        self.body = Some(entity.into());
        self.request_layout(cx);
    }
    pub fn clear_body(&mut self, cx: &mut Context<Self>) {
        self.body = None;
        self.request_layout(cx);
    }
    pub fn set_handler(
        &mut self,
        handler: impl Fn(&ViewEvent, &mut Window, &mut App) -> bool + 'static,
    ) {
        self.handler = Some(Rc::new(handler))
    }
    /// Validate unsupported transformations before changing the rendered view.
    pub fn set_properties(
        &mut self,
        props: ViewProperties,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Unsupported> {
        if props.transform.scale != 1. {
            return Err(Unsupported(
                "uniform transform of arbitrary native subtrees",
            ));
        }
        if props.cursor.native().is_none() {
            return Err(Unsupported("this platform cursor shape"));
        }
        if !props.visible || !props.enabled || !props.accepts_focus {
            if self.focus.is_focused(w)
                || ((!props.visible || !props.enabled) && self.subtree_focus(w, cx))
            {
                w.blur(cx)
            }
        }
        *self.link.props.borrow_mut() = props;
        self.request_layout(cx);
        Ok(())
    }
    pub fn set_geometry(&mut self, r: RectF, cx: &mut Context<Self>) {
        if self.properties().geometry != r {
            self.link.props.borrow_mut().geometry = r;
            self.request_layout(cx);
        }
    }
    pub fn add_child(
        &mut self,
        child: Entity<View>,
        cx: &mut Context<Self>,
    ) -> Result<(), &'static str> {
        if child.entity_id() == cx.entity_id()
            || self
                .ancestors()
                .iter()
                .any(|e| e.owner.upgrade().as_ref() == Some(&child))
        {
            return Err("a view cannot be its own ancestor");
        }
        if child.read(cx).parent().is_some() {
            return Err("take the child from its previous parent before attaching it");
        }
        let parent = Rc::downgrade(&self.link);
        child.update(cx, |v, cc| {
            *v.link.parent.borrow_mut() = Some(parent);
            v.link
                .stamp
                .set(MEASURE.fetch_add(1, Ordering::Relaxed) + 1);
            cc.notify();
        });
        self.children.push(child);
        self.request_layout(cx);
        Ok(())
    }
    pub fn take_child(
        &mut self,
        child: &Entity<View>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<View>> {
        let idx = self.children.iter().position(|c| c == child)?;
        let child = self.children.remove(idx);
        child.update(cx, |v, cc| {
            if v.subtree_focus(w, cc) {
                w.blur(cc)
            }
            *v.link.parent.borrow_mut() = None;
            v.hovered = false;
            cc.notify();
        });
        self.request_layout(cx);
        Some(child)
    }
    pub fn raise_child(&mut self, child: &Entity<View>, cx: &mut Context<Self>) {
        if let Some(i) = self.children.iter().position(|c| c == child) {
            if i + 1 != self.children.len() {
                self.children[i..].rotate_left(1);
                self.request_layout(cx);
            }
        }
    }
    fn ancestors(&self) -> Vec<Rc<Link>> {
        let mut parents = vec![];
        let mut next = self.link.parent();
        while let Some(p) = next {
            next = p.parent();
            parents.push(p)
        }
        parents
    }
    pub fn is_enabled(&self, _cx: &App) -> bool {
        self.properties().enabled && self.ancestors().iter().all(|p| p.props.borrow().enabled)
    }
    pub fn is_visible_in_tree(&self, _cx: &App) -> bool {
        self.properties().visible && self.ancestors().iter().all(|p| p.props.borrow().visible)
    }
    pub fn text_layout_mode(&self, _cx: &App) -> TextLayoutMode {
        self.properties()
            .text_layout_mode
            .or_else(|| {
                self.ancestors()
                    .iter()
                    .find_map(|p| p.props.borrow().text_layout_mode)
            })
            .unwrap_or_default()
    }
    pub fn map_to_window(&self, p: PointF, _cx: &App) -> PointF {
        let mut p = self.properties().map_to_parent(p);
        for a in self.ancestors() {
            p = a.props.borrow().map_to_parent(p)
        }
        p
    }
    pub fn map_from_window(&self, p: PointF, _cx: &App) -> PointF {
        let mut p = p;
        for a in self.ancestors().iter().rev() {
            p = a.props.borrow().map_from_parent(p)
        }
        self.properties().map_from_parent(p)
    }
    pub fn visible_frame(&self, cx: &App) -> RectF {
        if !self.is_visible_in_tree(cx) {
            return RectF::default();
        }
        let mut r = self.frame(cx);
        for a in self.ancestors() {
            if a.props.borrow().clips_children {
                let mut p = a.props.borrow().map_to_parent(PointF::default());
                let mut up = a.parent();
                while let Some(n) = up {
                    p = n.props.borrow().map_to_parent(p);
                    up = n.parent();
                }
                let g = a.props.borrow().geometry;
                r = crate::ui::painter::intersect(
                    r,
                    RectF {
                        x: p.x,
                        y: p.y,
                        width: g.width,
                        height: g.height,
                    },
                );
            }
        }
        r
    }
    pub fn frame(&self, cx: &App) -> RectF {
        let p = self.map_to_window(Default::default(), cx);
        let g = self.properties().geometry;
        RectF {
            x: p.x,
            y: p.y,
            width: g.width,
            height: g.height,
        }
    }
    pub fn is_hovered(&self) -> bool {
        self.properties().tracks_hover && self.hovered
    }
    #[cfg(feature = "gpui-test-support")]
    pub(crate) fn pointer_over(&self) -> bool {
        self.hovered
    }

    fn subtree_focus(&self, w: &Window, cx: &App) -> bool {
        self.focus.is_focused(w)
            || self.focus.contains_focused(w, cx)
            || self
                .children
                .iter()
                .any(|v| v.read(cx).subtree_focus(w, cx))
    }
    pub fn has_focus(&self, w: &Window) -> bool {
        self.focus.is_focused(w)
    }
    pub fn has_visible_focus(&self, w: &Window) -> bool {
        self.has_focus(w)
            && self.focus_reason.get() == FocusReason::Keyboard
            && w.is_window_active()
    }
    pub fn set_focus(&self, reason: FocusReason, w: &mut Window, cx: &mut App) -> bool {
        if !self.properties().accepts_focus || !self.is_enabled(cx) || !self.is_visible_in_tree(cx)
        {
            return false;
        }
        self.focus_reason.set(reason);
        if !self.focus.is_focused(w) {
            self.wanted_focus.set(Some(reason));
        }
        self.focus.focus(w, cx);
        true
    }
    pub fn request_layout(&self, cx: &mut Context<Self>) {
        let s = MEASURE.fetch_add(1, Ordering::Relaxed) + 1;
        self.link.stamp.set(s);
        for p in self.ancestors() {
            p.stamp.set(s)
        }
        cx.notify();
    }
    pub fn request_paint(&self, cx: &mut Context<Self>) {
        cx.notify()
    }
    pub fn measurement_generation(&self) -> u64 {
        self.link.stamp.get()
    }
    fn dispatch(&self, event: ViewEvent, w: &mut Window, cx: &mut Context<Self>) {
        let handled = self.handler.as_ref().is_some_and(|h| h(&event, w, cx));
        cx.emit(event);
        if handled {
            cx.stop_propagation()
        }
    }
}
impl Render for View {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.focus_subscriptions.is_none() {
            let enter = cx.on_focus(&self.focus, w, |this, w, cx| {
                let reason = this
                    .wanted_focus
                    .take()
                    .unwrap_or(if w.last_input_was_keyboard() {
                        FocusReason::Keyboard
                    } else {
                        FocusReason::Other
                    });
                this.focus_reason.set(reason);
                this.dispatch(ViewEvent::FocusIn(reason), w, cx);
                cx.notify()
            });
            let leave = cx.on_blur(&self.focus, w, |this, w, cx| {
                this.wanted_focus.take();
                this.dispatch(ViewEvent::FocusOut, w, cx);
                cx.notify()
            });
            self.focus_subscriptions = Some((enter, leave));
        }
        let p = self.properties();
        if !p.visible {
            return div().into_any_element();
        }
        let g = p.geometry;
        let t = p.transform.translation;
        let mut root = div()
            .id(("lawn-view", cx.entity_id()))
            .absolute()
            .left(px((g.x + t.x) as f32))
            .top(px((g.y + t.y) as f32))
            .w(px(g.width.max(0.) as f32))
            .h(px(g.height.max(0.) as f32))
            .opacity(p.opacity as f32);
        if p.clips_children {
            root = root
                .overflow_hidden()
                .rounded(px(p.child_clip_radius.max(0.) as f32))
        }
        if let Some(cursor) = p.cursor.native() {
            root = root.cursor(cursor)
        }
        let enabled = self.is_enabled(cx);
        if enabled && p.accepts_focus {
            root = root.track_focus(&self.focus).tab_stop(!p.click_focus_only);
        }
        if enabled && p.accepts_pointer {
            root = root.occlude().on_any_mouse_down(cx.listener(
                |this, e: &gpui::MouseDownEvent, w, cx| {
                    let pt = this.map_from_window(e.position.into(), cx);
                    if e.is_focusing() {
                        this.set_focus(FocusReason::Mouse, w, cx);
                    }
                    this.dispatch(
                        ViewEvent::PointerPress(PointerEvent {
                            device: if w.last_input_was_touch() {
                                PointerDevice::TouchScreen
                            } else {
                                PointerDevice::TouchPad
                            },
                            ..event::native::mouse_down(e, pt)
                        }),
                        w,
                        cx,
                    )
                },
            ));
            for b in gpui::MouseButton::all() {
                root = root.on_mouse_up(
                    b,
                    cx.listener(|this, e: &gpui::MouseUpEvent, w, cx| {
                        let pt = this.map_from_window(e.position.into(), cx);
                        this.dispatch(
                            ViewEvent::PointerRelease(PointerEvent {
                                device: if w.last_input_was_touch() {
                                    PointerDevice::TouchScreen
                                } else {
                                    PointerDevice::TouchPad
                                },
                                ..event::native::mouse_up(e, pt)
                            }),
                            w,
                            cx,
                        )
                    }),
                )
            }
            root = root.on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, w, cx| {
                let local = this.map_from_window(e.position.into(), cx);
                this.dispatch(
                    ViewEvent::PointerMove(PointerEvent {
                        position: local,
                        button: e.pressed_button.map(Into::into).unwrap_or_default(),
                        modifiers: event::native::modifiers(e.modifiers),
                        ..Default::default()
                    }),
                    w,
                    cx,
                )
            }));
        }
        if enabled && p.accepts_pointer {
            root = root.child(view_touch::long_press_layer(cx.weak_entity()));
        }
        if (p.tracks_hover || p.accepts_pointer) && enabled {
            root = root.on_hover(cx.listener(|this, on: &bool, w, cx| {
                this.hovered = *on;
                if this.properties().tracks_hover {
                    this.dispatch(ViewEvent::HoverChanged(*on), w, cx);
                }
                cx.notify();
            }))
        }
        if enabled {
            root = root
                .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, w, cx| {
                    this.dispatch(
                        ViewEvent::KeyPress(event::native::key(&e.keystroke, e.is_held)),
                        w,
                        cx,
                    )
                }))
                .on_key_up(cx.listener(|this, e: &gpui::KeyUpEvent, w, cx| {
                    this.dispatch(
                        ViewEvent::KeyRelease(event::native::key(&e.keystroke, false)),
                        w,
                        cx,
                    )
                }))
                .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, w, cx| {
                    let s = event::native::scroll(
                        e,
                        f32::from(w.line_height()),
                        w.viewport_size().into(),
                    );
                    this.dispatch(ViewEvent::Scroll(s), w, cx)
                }))
                .on_pinch(cx.listener(|this, e: &gpui::PinchEvent, w, cx| {
                    let g = this.pinch.event(e);
                    this.dispatch(ViewEvent::Gesture(g), w, cx)
                }));
        }
        if enabled {
            if let Some(body) = self.body.clone() {
                root = root.child(body)
            }
        } else if let Some(body) = self.body.clone() {
            root = root
                .child(body)
                .child(div().absolute().size_full().occlude())
        }
        if enabled && p.accepts_focus && p.accepts_text_input && self.focus.is_focused(w) {
            if let Some(client) = self.text_client.as_ref() {
                root = root.child(client.layer(self.focus.clone()));
            }
        }
        root.children(self.children.iter().cloned())
            .into_any_element()
    }
}
