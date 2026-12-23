// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Frame/input bridge for the stock GPUI ScrollHandle. Only the unrepresentable
//! (out-of-range or fractional-pixel) remainder is applied to the child with
//! GPUI's own prepaint offset, so native layout, hitboxes and text move together.
use super::{
    event,
    geometry::{PointF, SizeF},
    scroller::{Axis, Interruption, Scroller, Target},
};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    MouseDownEvent, Pixels, Point, ScrollDelta, ScrollHandle, ScrollSource, Task, Window, WindowId,
    point, px,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
type Shared = Rc<RefCell<Motion>>;
#[derive(Default)]
struct GestureTargets(std::collections::HashMap<WindowId, std::rc::Weak<RefCell<Motion>>>);
impl gpui::Global for GestureTargets {}
fn target(w: &Window, cx: &mut App) -> Option<Shared> {
    let win = w.window_handle().window_id();
    let t = cx.default_global::<GestureTargets>();
    t.0.retain(|_, v| {
        v.upgrade()
            .is_some_and(|m| m.borrow().present.upgrade().is_some())
    });
    t.0.get(&win).and_then(std::rc::Weak::upgrade)
}
fn precise(e: &gpui::ScrollEvent) -> bool {
    e.source == ScrollSource::Pointer && e.delta.precise()
}
pub(crate) fn dispatch(
    m: &Shared,
    e: &gpui::ScrollEvent,
    h: &ScrollHandle,
    dir: (bool, bool),
    w: &mut Window,
    cx: &mut App,
) -> bool {
    let taken = m.borrow_mut().scroll(e, h, dir, w, cx);
    if taken
        && precise(e)
        && !matches!(
            e.touch_phase,
            gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
        )
    {
        cx.default_global::<GestureTargets>()
            .0
            .insert(w.window_handle().window_id(), Rc::downgrade(m));
    }
    taken
}
pub(crate) struct Motion {
    pub model: Scroller,
    last_handle: Point<Pixels>,
    present: std::rc::Weak<()>,
    epoch: Option<Instant>,
    window: Option<WindowId>,
    active: Option<bool>,
    timer: Option<(f64, Task<()>)>,
    key_interrupt: Option<gpui::Subscription>,
}
impl Motion {
    pub fn new() -> Shared {
        Rc::new(RefCell::new(Self {
            model: Scroller::new(Target::default()),
            last_handle: Default::default(),
            present: Default::default(),
            epoch: None,
            window: None,
            active: None,
            timer: None,
            key_interrupt: None,
        }))
    }
    fn now(&mut self, cx: &App) -> f64 {
        let t = cx.background_executor().now();
        t.saturating_duration_since(*self.epoch.get_or_insert(t))
            .as_secs_f64()
            * 1000.
    }
    fn layout(&mut self, h: &ScrollHandle, dir: (bool, bool)) {
        let s = h.bounds().size;
        let max = h.max_offset();
        let (w, hg) = (f64::from(s.width), f64::from(s.height));
        self.model.set_axes(
            Axis::for_viewport(w, w + f64::from(max.x), dir.0),
            Axis::for_viewport(hg, hg + f64::from(max.y), dir.1),
        );
        let off = h.offset();
        if off != self.last_handle {
            self.model.view_moved(PointF {
                x: -f64::from(off.x),
                y: -f64::from(off.y),
            });
            self.last_handle = off
        }
    }
    pub fn position(&self, h: &ScrollHandle) -> PointF {
        let off = h.offset();
        if off == self.last_handle {
            self.model.position()
        } else {
            PointF {
                x: -f64::from(off.x),
                y: -f64::from(off.y),
            }
        }
    }
    pub fn jump(&mut self, h: &ScrollHandle, p: PointF) {
        self.model.view_moved(p);
        self.apply(h)
    }
    fn apply(&mut self, h: &ScrollHandle) {
        let v = self.model.position();
        let max = h.max_offset();
        let off = point(
            px(-(v.x.clamp(0., f64::from(max.x)) as f32)),
            px(-(v.y.clamp(0., f64::from(max.y)) as f32)),
        );
        self.last_handle = off;
        if h.offset() != off {
            h.set_offset(off)
        }
    }
    fn wheel_timer(&mut self, now: f64, window: &mut Window, cx: &mut App) {
        let deadline = self.model.wheel_deadline();
        if self.timer.as_ref().map(|t| t.0) != deadline {
            let owner = window.current_view();
            self.timer = deadline.map(|t| {
                let delay = cx
                    .background_executor()
                    .timer(Duration::from_secs_f64(((t - now) / 1000.).max(0.)));
                let task = window.spawn(cx, async move |cx| {
                    delay.await;
                    let _ = cx.update(|_, cx| cx.notify(owner));
                });
                (t, task)
            })
        }
    }
    pub fn scroll(
        &mut self,
        e: &gpui::ScrollEvent,
        h: &ScrollHandle,
        dir: (bool, bool),
        w: &mut Window,
        cx: &mut App,
    ) -> bool {
        self.layout(h, dir);
        let s = h.bounds().size;
        let ev = event::native::scroll(
            e,
            15.,
            SizeF {
                width: s.width.into(),
                height: s.height.into(),
            },
        );
        let now = self.now(cx);
        let consumed =
            if e.source == ScrollSource::Touch || matches!(e.delta, ScrollDelta::Pages(_)) {
                // GPUI already synthesizes every touchscreen momentum delta. Applying a
                // second flick to those events would double the distance travelled.
                if matches!(e.delta, ScrollDelta::Pages(_)) && self.model.paged() {
                    return false;
                }
                let p = self.model.position();
                let m = h.max_offset();
                let to = PointF {
                    x: if dir.0 {
                        (p.x + ev.delta_x).clamp(0., f64::from(m.x))
                    } else {
                        p.x
                    },
                    y: if dir.1 {
                        (p.y + ev.delta_y).clamp(0., f64::from(m.y))
                    } else {
                        p.y
                    },
                };
                self.model.view_moved(to);
                to != p
            } else {
                self.model.handle_scroll(&ev, now, now)
            };
        self.apply(h);
        // Wheel expiry is scheduled in prepaint, where GPUI exposes the owning view.
        if consumed || self.model.frame_requested() {
            w.refresh()
        }
        consumed
    }
}
/// The nearest Lawn ScrollView whose *actual GPUI content subtree* is
/// being prepainted. This borrows the native viewport/Scroller state; it is
/// not a retained parent tree or a second scroll implementation.
///
/// Cutefish TextArea::enclosingScrollView walks View parents. GPUI's
/// arbitrary Elements have no public parent walk, so expose the same
/// relationship privately while prepainting this specific native subtree.
#[derive(Clone)]
pub(crate) struct EnclosingScrollView {
    motion: std::rc::Weak<RefCell<Motion>>,
    handle: ScrollHandle,
    directions: (bool, bool),
    window: WindowId,
}
thread_local! {
    static SCROLL_ANCESTORS: RefCell<Vec<EnclosingScrollView>> = const { RefCell::new(Vec::new()) };
}
struct AncestorScope;
impl Drop for AncestorScope {
    fn drop(&mut self) {
        SCROLL_ANCESTORS.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}
pub(crate) fn enclosing_scroll_view(window: &Window) -> Option<EnclosingScrollView> {
    let id = window.window_handle().window_id();
    SCROLL_ANCESTORS.with(|stack| {
        stack
            .borrow()
            .iter()
            .rev()
            .find(|a| a.window == id)
            .cloned()
    })
}
fn content_offset(pos: PointF, scale: f64) -> Point<Pixels> {
    point(
        px((-(pos.x * scale).round() / scale) as f32),
        px((-(pos.y * scale).round() / scale) as f32),
    )
}
impl EnclosingScrollView {
    fn live_motion(&self) -> Option<Shared> {
        let motion = self.motion.upgrade()?;
        {
            let m = motion.borrow();
            if m.window != Some(self.window) || m.present.upgrade().is_none() {
                return None;
            }
        }
        Some(motion)
    }

    pub(crate) fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.live_motion()?;
        Some(self.handle.bounds())
    }

    /// As ScrollView::setScrollPosition: clamp the requested scroll, cancel
    /// the gesture/coast and move native layout. Returns the *actual*
    /// whole-device-pixel translation of the subtree, so the selecting area
    /// can immediately map the stationary pointer into the moved content.
    /// Some(zero) means an enclosing viewport exists but is at its limit;
    /// it must not fall through to the area's own scroll position.
    pub(crate) fn move_selection(
        &self,
        delta: Point<Pixels>,
        w: &mut Window,
    ) -> Option<Point<Pixels>> {
        if w.window_handle().window_id() != self.window {
            return None;
        }
        let motion = self.live_motion()?;
        let mut m = motion.borrow_mut();
        let old = m.position(&self.handle);
        let max = self.handle.max_offset();
        let next = PointF {
            x: if self.directions.0 {
                (old.x + f64::from(delta.x)).clamp(0., f64::from(max.x))
            } else {
                0.
            },
            y: if self.directions.1 {
                (old.y + f64::from(delta.y)).clamp(0., f64::from(max.y))
            } else {
                0.
            },
        };
        let scale = f64::from(w.scale_factor());
        let moved = content_offset(next, scale) - content_offset(old, scale);
        m.jump(&self.handle, next);
        if next != old {
            w.refresh();
        }
        Some(moved)
    }
}

pub(crate) struct ElasticContent {
    pub child: AnyElement,
    pub motion: Shared,
    pub handle: ScrollHandle,
    pub directions: (bool, bool),
}
impl Element for ElasticContent {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        w: &mut Window,
        c: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(w, c), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        w: &mut Window,
        cx: &mut App,
    ) {
        let mut m = self.motion.borrow_mut();
        let win = w.window_handle().window_id();
        let active = w.is_window_active();
        let now = m.now(cx);
        if m.window.is_some_and(|i| i != win) {
            m.model.cancel(true);
            m.timer = None;
        }
        if m.active == Some(true) && !active {
            m.model.interrupt(Interruption::Deactivated, now)
        }
        m.window = Some(win);
        m.active = Some(active);
        m.layout(&self.handle, self.directions);
        // ScrollHandle keeps the fractional request, but GPUI may already
        // have pixel-snapped it before this subtree. The handle's child
        // bounds are recorded *before* scrolling, so the actual displacement
        // is observable without assuming either native tie-breaking policy.
        let applied = self
            .handle
            .bounds_for_item(0)
            .map_or(self.handle.offset(), |raw| bounds.origin - raw.origin);
        let origin = w.pixel_snap_point(w.element_offset());
        m.model.tick(now);
        m.apply(&self.handle);
        if m.model.is_active() {
            if m.key_interrupt.is_none() {
                let weak = Rc::downgrade(&self.motion);
                let handle = self.handle.clone();
                // Cutefish interrupts a coast for any key press in its window,
                // including keys sent to a focused sibling. We do not consume,
                // save or inspect the keystroke.
                m.key_interrupt = Some(cx.intercept_keystrokes(move |_, window, _cx| {
                    if let Some(m) = weak.upgrade() {
                        let mut m = m.borrow_mut();
                        if m.window == Some(window.window_handle().window_id())
                            && m.present.upgrade().is_some()
                            && m.model.is_active()
                        {
                            m.model.cancel(true);
                            m.apply(&handle);
                            window.refresh();
                        }
                    }
                }));
            }
        } else {
            m.key_interrupt = None;
        }
        let pos = m.model.position();
        let scale = f64::from(w.scale_factor());
        let offset = content_offset(pos, scale) - applied;
        if m.model.frame_requested() {
            w.request_animation_frame()
        }
        m.wheel_timer(now, w, cx);
        drop(m);
        SCROLL_ANCESTORS.with(|stack| {
            stack.borrow_mut().push(EnclosingScrollView {
                motion: Rc::downgrade(&self.motion),
                handle: self.handle.clone(),
                directions: self.directions,
                window: win,
            });
        });
        let _scope = AncestorScope;
        w.with_absolute_element_offset(origin + offset, |w| {
            self.child.prepaint(w, cx);
        });
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        w: &mut Window,
        c: &mut App,
    ) {
        let m = self.motion.clone();
        let h = self.handle.clone();
        let present = Rc::new(());
        m.borrow_mut().present = Rc::downgrade(&present);
        let mc = m.clone();
        let hc = h.clone();
        let dir = self.directions;
        w.on_mouse_event(move |e: &gpui::ScrollEvent, phase, w, cx| {
            let _keep_in_frame = &present;
            if !phase.capture() || !precise(e) {
                return;
            }
            if let Some(owned) = target(w, cx) {
                if Rc::ptr_eq(&mc, &owned) {
                    if matches!(
                        e.touch_phase,
                        gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
                    ) {
                        cx.default_global::<GestureTargets>()
                            .0
                            .remove(&w.window_handle().window_id());
                    }
                    owned.borrow_mut().scroll(e, &hc, dir, w, cx);
                    cx.stop_propagation();
                }
            } else if !matches!(
                e.touch_phase,
                gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
            ) {
                let mut m = mc.borrow_mut();
                if m.model.is_active() {
                    let now = m.now(cx);
                    m.model.interrupt(Interruption::ScrollBegan, now);
                    m.apply(&hc);
                    w.refresh();
                }
            }
        });
        let owner = w.current_view();
        w.on_mouse_event(move |_: &MouseDownEvent, phase, _w, cx| {
            if !phase.capture() {
                return;
            }
            let mut m = m.borrow_mut();
            let was = m.model.is_active();
            if was {
                m.model.cancel(true);
                m.apply(&h);
                cx.notify(owner)
            }
        });
        self.child.paint(w, c);
    }
}
