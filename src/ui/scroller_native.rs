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
    point, px, size,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
type Shared = Rc<RefCell<Motion>>;
#[derive(Default)]
struct GestureTargets {
    owners: std::collections::HashMap<WindowId, std::rc::Weak<RefCell<Motion>>>,
    // Only a real Started establishes a native finger sequence. A zero
    // delta start also matters; ownership may be claimed on later movement.
    phased: std::collections::HashSet<WindowId>,
}
impl gpui::Global for GestureTargets {}
enum GestureTarget {
    Live(Shared),
    Retired,
}
fn target(w: &Window, cx: &mut App) -> Option<GestureTarget> {
    let win = w.window_handle().window_id();
    // Retain a local tombstone while the old stream could still send Moved.
    // A hidden/dropped widget must not hand its ongoing stream to a sibling.
    let windows = cx.windows();
    let t = cx.default_global::<GestureTargets>();
    let live = |id: &WindowId| *id == win || windows.iter().any(|w| w.window_id() == *id);
    t.owners.retain(|id, _| live(id));
    t.phased.retain(live);
    t.owners.get(&win).map(|weak| {
        weak.upgrade()
            .filter(|m| {
                let motion = m.borrow();
                motion.window == Some(win) && motion.present.upgrade().is_some()
            })
            .map_or(GestureTarget::Retired, GestureTarget::Live)
    })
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
    let win = w.window_handle().window_id();
    let phased = if precise(e) {
        let targets = cx.default_global::<GestureTargets>();
        if e.touch_phase == gpui::TouchPhase::Started {
            targets.phased.insert(win);
        }
        targets.phased.contains(&win)
    } else {
        false
    };
    let taken = m.borrow_mut().scroll(e, h, dir, phased, w, cx);
    if precise(e) {
        let targets = cx.default_global::<GestureTargets>();
        if matches!(
            e.touch_phase,
            gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
        ) {
            targets.phased.remove(&win);
        } else if taken && phased {
            targets.owners.insert(win, Rc::downgrade(m));
        }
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
    // GPUI stock Wayland has ambiguous Moved events with no native stop.
    // Only a genuine Started may establish a paged pointer stream.
    paged_stream: bool,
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
            paged_stream: false,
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
        let axes = if self.model.paged() {
            let content = h
                .bounds_for_item(0)
                .map_or(size(px(0.), px(0.)), |b| b.size);
            (
                Axis::for_paged_viewport(w, content.width.into(), dir.0),
                Axis::for_paged_viewport(hg, content.height.into(), dir.1),
            )
        } else {
            (
                Axis::for_viewport(w, w + f64::from(max.x), dir.0),
                Axis::for_viewport(hg, hg + f64::from(max.y), dir.1),
            )
        };
        let off = h.offset();
        // GPUI may clamp a handle automatically during resize. That is not a
        // programmatic jump: preserve the old page number across geometry.
        let clamped = point(
            self.last_handle.x.clamp(-max.x, px(0.)),
            self.last_handle.y.clamp(-max.y, px(0.)),
        );
        let geometry_clamped = self.model.paged() && self.model.axes() != axes && clamped == off;
        if off != self.last_handle && !geometry_clamped {
            self.model.view_moved(PointF {
                x: -f64::from(off.x),
                y: -f64::from(off.y),
            });
        }
        self.last_handle = off;
        self.model.set_axes(axes.0, axes.1);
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
    pub fn set_paged(&mut self, h: &ScrollHandle, enabled: bool) {
        if self.model.paged() != enabled {
            self.paged_stream = false;
            self.model.set_paged(enabled);
            self.apply(h);
        }
    }
    pub fn cancel(&mut self, h: &ScrollHandle) {
        self.model.cancel(true);
        self.apply(h);
    }
    fn retire(&mut self, h: &ScrollHandle) {
        self.model.cancel_input(true);
        self.paged_stream = false;
        self.timer = None;
        self.key_interrupt = None;
        self.apply(h);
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
        phased: bool,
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
        let pointer = precise(e);
        let paged = pointer && phased && self.model.accepts_paging();
        if pointer && !phased && (self.model.paged() || e.touch_phase != gpui::TouchPhase::Moved) {
            return false;
        }
        if pointer && self.model.paged() {
            if e.touch_phase == gpui::TouchPhase::Started {
                self.paged_stream = paged;
            } else if !self.paged_stream {
                // Stock Wayland/X11 and non-finger continuous input have no
                // authoritative release; never strand a pager off-grid.
                return false;
            }
            if matches!(
                e.touch_phase,
                gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
            ) {
                self.paged_stream = false;
            }
        }
        let consumed = if pointer && e.touch_phase == gpui::TouchPhase::Cancelled {
            let was = self.model.is_active() || paged;
            self.retire(h);
            was
        } else if (pointer && !phased)
            || e.source == ScrollSource::Touch
            || matches!(e.delta, ScrollDelta::Pages(_))
        {
            // Stock backends can emit standalone Moved without a matching
            // start or end. Apply the delta once, bounded, without claiming
            // a stream or inventing inertia/elastic release.
            // GPUI already synthesizes every touchscreen momentum delta. Applying a
            // second flick to those events would double the distance travelled.
            // No distinct touchscreen finger-release/momentum phase in
            // GPUI's synthesized stream: leave paged touchscreen handling
            // to the caller rather than moving a pager off-grid forever.
            if self.model.paged() {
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
        } else if matches!(e.delta, ScrollDelta::Lines(_)) {
            self.model.native_wheel(
                PointF {
                    x: ev.delta_x,
                    y: ev.delta_y,
                },
                now,
                ev.modifiers,
            )
        } else {
            if pointer && e.touch_phase == gpui::TouchPhase::Started {
                self.model.begin_input();
            }
            self.model.handle_scroll(&ev, now, now) || paged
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
        if m.window.is_some_and(|i| i != win)
            || (m.window.is_some() && m.present.upgrade().is_none())
            || (m.active == Some(true) && !active)
        {
            m.retire(&self.handle);
            // Only remove this viewport's own local stream. A sibling may
            // already have received a newer native Started event.
            let targets = cx.default_global::<GestureTargets>();
            for owner in targets.owners.values_mut() {
                if owner
                    .upgrade()
                    .is_some_and(|owner| Rc::ptr_eq(&owner, &self.motion))
                {
                    *owner = std::rc::Weak::new();
                }
            }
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
            let target = target(w, cx);
            if e.touch_phase == gpui::TouchPhase::Started {
                // Capture happens before the new stream is offered to a
                // viewport in bubble dispatch.
                cx.default_global::<GestureTargets>()
                    .phased
                    .remove(&w.window_handle().window_id());
                let remove = match target {
                    Some(GestureTarget::Live(owned)) if Rc::ptr_eq(&mc, &owned) => {
                        owned.borrow_mut().retire(&hc);
                        w.refresh();
                        true
                    }
                    Some(GestureTarget::Retired) => true,
                    _ => false,
                };
                if remove {
                    cx.default_global::<GestureTargets>()
                        .owners
                        .remove(&w.window_handle().window_id());
                }
                return;
            }
            if let Some(target) = target {
                let owns = matches!(&target, GestureTarget::Retired)
                    || matches!(&target, GestureTarget::Live(owned) if Rc::ptr_eq(&mc, owned));
                if owns {
                    if matches!(
                        e.touch_phase,
                        gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
                    ) {
                        let targets = cx.default_global::<GestureTargets>();
                        let win = w.window_handle().window_id();
                        targets.owners.remove(&win);
                        targets.phased.remove(&win);
                    }
                    if let GestureTarget::Live(owned) = target {
                        owned.borrow_mut().scroll(e, &hc, dir, true, w, cx);
                    }
                    cx.stop_propagation();
                }
            } else if matches!(
                e.touch_phase,
                gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled
            ) {
                // No viewport consumed this started sequence.
                cx.default_global::<GestureTargets>()
                    .phased
                    .remove(&w.window_handle().window_id());
            } else {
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
