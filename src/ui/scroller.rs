//! Cutefish ui/scroller.cpp. Coordinates are positive toward the end of the
//! content; timestamps are monotonic milliseconds (not frame intervals).
use super::{
    event::{CONTROL_MODIFIER, SHIFT_MODIFIER, ScrollEvent},
    geometry::PointF,
};
use std::collections::VecDeque;
const H: u8 = 1;
const V: u8 = 2;
const FRICTION: f64 = 4.5;
const SPRING: f64 = 18.;
const RESISTANCE: f64 = 0.55;
const MIN_FLICK: f64 = 40.;
const MAX_FLICK: f64 = 6000.;
const STOP_SPEED: f64 = 5.;
const VELOCITY_TIMEOUT: f64 = 80.;
const VELOCITY_WINDOW: f64 = 100.;
const VELOCITY_SAMPLES: usize = 10;
const SAMPLE_MIN: f64 = 2.;
const SAMPLE_MAX: f64 = 20.;
const MAX_PREDICTION: f64 = 8.;
const PAGE_FLICK: f64 = 400.;
const SNAP: f64 = 180.;
const SNAP_PAGE: f64 = 220.;
const MIN_SNAP: f64 = 120.;
const WHEEL_STEP: f64 = 120.;
pub const RESAMPLE_LATENCY: f64 = 5.;
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn same(a: PointF, b: PointF) -> bool {
    (a.x - b.x).abs() <= 1e-12 && (a.y - b.y).abs() <= 1e-12
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Axis {
    pub minimum: f64,
    pub maximum: f64,
    pub viewport: f64,
    pub enabled: bool,
}
impl Axis {
    fn bound(self, v: f64) -> f64 {
        v.clamp(self.minimum, self.minimum.max(self.maximum))
    }
    pub fn for_viewport(viewport: f64, content: f64, enabled: bool) -> Self {
        Self {
            minimum: 0.,
            maximum: (content - viewport).max(0.),
            viewport,
            enabled: enabled && content > viewport,
        }
    }
    /// Like the original paged target, a single nonempty page can rubber-band
    /// at both ends even though its bounded scroll range is zero.
    pub fn for_paged_viewport(viewport: f64, content: f64, enabled: bool) -> Self {
        let mut axis = Self::for_viewport(viewport, content, enabled);
        axis.enabled = enabled && viewport > 0. && content >= viewport;
        axis
    }
    /// Viewport-sized pages, including the original single-page elastic case.
    pub fn for_pages(viewport: f64, pages: usize) -> Self {
        Self::for_paged_viewport(viewport, viewport * pages as f64, pages != 0)
    }
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Target {
    pub horizontal: Axis,
    pub vertical: Axis,
    pub position: PointF,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interruption {
    Input,
    Deactivated,
    FingersDown,
    ScrollBegan,
}
/// Maps a compositor's unsigned 32-bit clock to the frame clock; the lowest
/// observed delivery delay wins. Share across scrollers receiving one clock.
#[derive(Default, Debug)]
pub struct EventClock {
    offset: Option<f64>,
}
impl EventClock {
    pub fn map(&mut self, timestamp: u32, now: f64) -> f64 {
        if timestamp == 0 {
            return now;
        }
        let timestamp = f64::from(timestamp);
        let delay = now - timestamp;
        if self.offset.is_none_or(|o| delay < o || delay > o + 1000.) {
            self.offset = Some(delay);
        }
        timestamp + self.offset.unwrap()
    }
}
#[derive(Clone, Copy, Debug)]
struct Sample {
    time: f64,
    position: PointF,
}
/// A precise position plus target geometry, mirroring Scroller::Target without
/// borrowing a widget between input and frame callbacks.
#[derive(Debug)]
pub struct Scroller {
    target: Target,
    samples: VecDeque<Sample>,
    drag: PointF,
    shown_drag: PointF,
    coast: PointF,
    velocity: PointF,
    snap_target: PointF,
    snap_duration: PointF,
    snap_velocity: PointF,
    accumulated: PointF,
    shown_time: f64,
    coast_time: f64,
    axes: u8,
    drag_axes: u8,
    wheel_until: Option<f64>,
    input_gesture: bool,
    axis_chosen: bool,
    gesture: bool,
    coasting: bool,
    extrapolated: bool,
    consumed: bool,
    cancelled: bool,
    elastic: bool,
    paged: bool,
    frame_requested: bool,
    attached: bool,
}
impl Scroller {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            samples: Default::default(),
            drag: Default::default(),
            shown_drag: Default::default(),
            coast: Default::default(),
            velocity: Default::default(),
            snap_target: Default::default(),
            snap_duration: Default::default(),
            snap_velocity: Default::default(),
            accumulated: Default::default(),
            shown_time: f64::NEG_INFINITY,
            coast_time: 0.,
            axes: H | V,
            drag_axes: 0,
            wheel_until: None,
            input_gesture: false,
            axis_chosen: false,
            gesture: false,
            coasting: false,
            extrapolated: false,
            consumed: false,
            cancelled: false,
            elastic: true,
            paged: false,
            frame_requested: false,
            attached: true,
        }
    }
    pub fn axes(&self) -> (Axis, Axis) {
        (self.target.horizontal, self.target.vertical)
    }
    pub fn set_axes(&mut self, horizontal: Axis, vertical: Axis) {
        let (old_x, old_y) = self.axes();
        if (old_x, old_y) == (horizontal, vertical) {
            return;
        }
        if self.paged {
            // An outstanding snap targets the OLD viewport and extent. Finish
            // it before replacing geometry, then keep its page number across
            // a resize. Never render an obsolete out-of-range animation.
            let was_active = self.is_active();
            self.cancel(true);
            self.frame_requested = false;
            self.wheel_until = None;
            let position = self.position();
            let resize = |pos: f64, old: Axis, new: Axis| {
                if !new.enabled {
                    return new.bound(pos);
                }
                if old.enabled
                    && old.viewport > 0.
                    && (old.viewport != new.viewport || old.minimum != new.minimum || was_active)
                {
                    let index = ((pos - old.minimum) / old.viewport).round();
                    return new.bound(new.minimum + index * new.viewport);
                }
                new.bound(pos)
            };
            self.target.position = p(
                resize(position.x, old_x, horizontal),
                resize(position.y, old_y, vertical),
            );
        }
        self.target.horizontal = horizontal;
        self.target.vertical = vertical;
    }
    pub fn set_elastic(&mut self, enabled: bool) {
        self.elastic = enabled
    }
    pub fn set_paged(&mut self, enabled: bool) {
        if self.paged != enabled {
            self.cancel(true);
            self.frame_requested = false;
            self.wheel_until = None;
            self.paged = enabled;
        }
    }
    pub fn paged(&self) -> bool {
        self.paged
    }
    /// A pager reserves a precise gesture while deciding its axis. A
    /// sub-threshold sample must not also move an enclosing ordinary scroller.
    pub fn accepts_paging(&self) -> bool {
        self.paged && (self.target.horizontal.enabled || self.target.vertical.enabled)
    }
    /// Fractional viewport progress, including elastic overshoot.
    pub fn page_progress(&self) -> PointF {
        let t = self.target;
        let progress = |pos: f64, axis: Axis| {
            if axis.enabled && axis.viewport > 0. {
                (pos - axis.minimum) / axis.viewport
            } else {
                0.
            }
        };
        p(
            progress(t.position.x, t.horizontal),
            progress(t.position.y, t.vertical),
        )
    }
    /// Without a window upstream samples immediately instead of awaiting a frame.
    pub fn set_attached(&mut self, attached: bool) {
        self.attached = attached
    }
    pub fn position(&self) -> PointF {
        self.target.position
    }
    pub fn is_active(&self) -> bool {
        self.gesture || self.coasting
    }
    pub fn is_scrolling(&self) -> bool {
        (self.gesture && self.consumed) || self.coasting || self.wheel_until.is_some()
    }
    pub fn frame_requested(&self) -> bool {
        self.frame_requested
    }
    pub fn wheel_deadline(&self) -> Option<f64> {
        self.wheel_until
    }
    pub fn expire_wheel(&mut self, now: f64) {
        if self.wheel_until.is_some_and(|end| now >= end) {
            self.wheel_until = None
        }
    }
    pub fn defer_hover(&self) -> bool {
        let t = self.target;
        self.gesture && self.consumed
            || self.coasting
                && (self.paged
                    || t.position.x != t.horizontal.bound(t.position.x)
                    || t.position.y != t.vertical.bound(t.position.y)
                    || self.velocity.x.hypot(self.velocity.y) > 100.)
    }
    pub fn view_moved(&mut self, position: PointF) {
        self.target.position = position;
        self.cancel(false)
    }
    pub fn cancel(&mut self, restore: bool) {
        let active = self.is_active();
        let snapping = self.paged && self.coasting;
        let moved = self.paged && self.gesture && self.consumed;
        self.gesture = false;
        self.coasting = false;
        self.extrapolated = false;
        if !self.consumed {
            self.input_gesture = false
        }
        self.consumed = false;
        self.velocity = Default::default();
        self.samples.clear();
        self.cancelled |= active;
        if !restore || !active {
            return;
        }
        let t = self.target;
        if snapping {
            self.target.position = self.snap_target
        } else if moved {
            self.target.position = p(
                page(t.position.x, 0., t.horizontal),
                page(t.position.y, 0., t.vertical),
            )
        } else if !self.paged {
            self.target.position = p(
                t.horizontal.bound(t.position.x),
                t.vertical.bound(t.position.y),
            )
        }
    }
    /// Terminal cancellation (seat/pointer/window loss, hidden content, or
    /// an explicitly cancelled platform stream). Unlike an ordinary input
    /// interruption, the old stream will never send a matching stop.
    /// A cancellation never estimates a flick or starts new motion.
    pub fn cancel_input(&mut self, restore: bool) {
        self.cancel(restore);
        self.input_gesture = false;
        self.cancelled = false;
        self.wheel_until = None;
        self.frame_requested = false;
    }
    /// A platform with an explicit gesture-start event can recover from a
    /// stale input stream. A valid running page snap is not interrupted until
    /// real movement catches it, just as in the original Scroller.
    pub fn begin_input(&mut self) {
        if self.input_gesture && self.gesture {
            self.cancel_input(true);
        }
        self.input_gesture = false;
        self.cancelled = false;
    }
    fn settle(&mut self, now: f64) {
        if self.paged && self.coasting {
            return;
        }
        let t = if self.shown_time.is_finite() {
            self.shown_time
        } else {
            now - RESAMPLE_LATENCY
        };
        self.cancel(false);
        self.start_coast(self.target.position, t)
    }
    pub fn stop_coast(&mut self, now: f64) {
        if self.coasting {
            self.settle(now)
        }
    }
    pub fn interrupt(&mut self, i: Interruption, now: f64) {
        match i {
            Interruption::Input => self.cancel(true),
            Interruption::Deactivated => self.cancel_input(true),
            Interruption::FingersDown => self.stop_coast(now),
            Interruption::ScrollBegan if self.is_active() => self.settle(now),
            _ => (),
        }
    }
    fn drag_position(&self, v: f64, a: Axis) -> f64 {
        let edge = a.bound(v);
        if !self.elastic || a.viewport <= 0. {
            return edge;
        }
        let d = v - edge;
        if self.paged {
            let limit = a.viewport / 4.;
            edge + limit * d / (d.abs() + limit)
        } else {
            edge + d * RESISTANCE / (1. + d.abs() * RESISTANCE / a.viewport)
        }
    }
    fn unbounded(&self, v: f64, a: Axis) -> f64 {
        let edge = a.bound(v);
        if !self.elastic || a.viewport <= 0. {
            return edge;
        }
        let d = v - edge;
        if self.paged {
            let limit = a.viewport / 4.;
            edge + limit * d / (limit - d.abs()).max(1.)
        } else {
            edge + d / (RESISTANCE * (1. - d.abs() / a.viewport).max(0.01))
        }
    }
    fn content(&self, d: PointF) -> PointF {
        let mut out = self.target.position;
        if self.drag_axes & H != 0 {
            out.x = self.drag_position(d.x, self.target.horizontal)
        }
        if self.drag_axes & V != 0 {
            out.y = self.drag_position(d.y, self.target.vertical)
        }
        out
    }
    fn current_drag(&self) -> PointF {
        let t = self.target;
        p(
            self.unbounded(t.position.x, t.horizontal),
            self.unbounded(t.position.y, t.vertical),
        )
    }
    fn begin(&mut self) {
        self.gesture = true;
        self.coasting &= self.paged;
        self.extrapolated = false;
        self.consumed = false;
        self.cancelled = false;
        self.velocity = Default::default();
        self.accumulated = Default::default();
        self.samples.clear();
        self.axes = H | V;
        self.drag_axes = 0;
        self.axis_chosen = false;
        self.shown_time = f64::NEG_INFINITY;
        self.drag = self.current_drag();
        self.shown_drag = self.drag
    }
    fn add_sample(&mut self, time: f64) {
        let time = self.samples.back().map_or(time, |s| s.time.max(time));
        self.samples.push_back(Sample {
            time,
            position: self.drag,
        });
        self.extrapolated = false;
        while self.samples[0].time < time - 2. * VELOCITY_WINDOW {
            self.samples.pop_front();
        }
        if self.attached {
            self.frame_requested = true
        } else {
            self.advance(time + RESAMPLE_LATENCY)
        }
    }
    fn resample(&self, time: f64, predict: bool) -> (PointF, bool) {
        let n = self.samples.len();
        let last = self.samples[n - 1];
        if time >= last.time {
            if !predict || time == last.time || n < 2 {
                return (last.position, false);
            }
            let prev = self.samples[n - 2];
            let interval = last.time - prev.time;
            if !(SAMPLE_MIN..=SAMPLE_MAX).contains(&interval) {
                return (last.position, false);
            }
            let ahead = (time - last.time).min((interval / 2.).min(MAX_PREDICTION));
            return (
                last.position + (last.position - prev.position) * (ahead / interval),
                true,
            );
        }
        for i in (1..n).rev() {
            let before = self.samples[i - 1];
            if before.time > time {
                continue;
            }
            let after = self.samples[i];
            return (
                before.position
                    + (after.position - before.position)
                        * ((time - before.time) / (after.time - before.time)),
                false,
            );
        }
        (self.samples[0].position, false)
    }
    fn flick(&self) -> PointF {
        let n = self.samples.len();
        let end = self.samples[n - 1].time;
        let mut first = n - 1;
        while first > 0
            && n - first < VELOCITY_SAMPLES
            && end - self.samples[first - 1].time <= VELOCITY_WINDOW
        {
            first -= 1
        }
        let count = (n - first) as f64;
        let (mut mean_t, mut mean_p) = (0., PointF::default());
        for s in self.samples.range(first..) {
            mean_t += s.time / count;
            mean_p += self.content(s.position) / count
        }
        let (mut var, mut cov) = (0., PointF::default());
        for s in self.samples.range(first..) {
            let dt = s.time - mean_t;
            var += dt * dt;
            cov += (self.content(s.position) - mean_p) * dt
        }
        if var <= 0. {
            return PointF::default();
        }
        let v = cov * (1000. / var);
        let limit = |x: f64| {
            if x.abs() < MIN_FLICK {
                0.
            } else {
                x.clamp(-MAX_FLICK, MAX_FLICK)
            }
        };
        p(limit(v.x), limit(v.y))
    }
    /// Supply both clocks explicitly (GPUI supplies delivery time for both when
    /// a device timestamp is unavailable). Wheel activity expires on delivery time.
    pub fn handle_scroll(&mut self, e: &ScrollEvent, time: f64, now: f64) -> bool {
        self.expire_wheel(now);
        if !e.precise {
            if self.paged {
                return false;
            }
            let d = if e.value120_x != 0 || e.value120_y != 0 {
                p(
                    -f64::from(e.value120_x) * 45. / 120.,
                    -f64::from(e.value120_y) * 45. / 120.,
                )
            } else {
                p(-e.delta_x, -e.delta_y) * 4.5
            };
            return self.delta(d, time, now, true, e.modifiers);
        }
        if e.stop {
            self.input_gesture = false;
            if !self.gesture {
                return false;
            }
            let consumed = self.consumed;
            self.release(time);
            return consumed;
        }
        if !self.input_gesture {
            self.input_gesture = true;
            self.begin()
        } else if !self.gesture && !self.cancelled {
            self.begin()
        }
        if self.cancelled {
            return true;
        }
        self.delta(p(-e.delta_x, -e.delta_y), time, now, false, e.modifiers)
    }
    /// GPUI line deltas are already converted to logical pixels by the
    /// native adapter, unlike an original raw value120 event.
    #[cfg(feature = "gpui-fast")]
    pub(crate) fn native_wheel(&mut self, delta: PointF, now: f64, modifiers: u32) -> bool {
        self.expire_wheel(now);
        if self.paged {
            return false;
        }
        self.delta(p(-delta.x, -delta.y), now, now, true, modifiers)
    }
    fn delta(&mut self, mut d: PointF, time: f64, now: f64, wheel: bool, mods: u32) -> bool {
        let x = self.target.horizontal;
        let y = self.target.vertical;
        if wheel {
            self.cancel(true);
            if mods & SHIFT_MODIFIER != 0 || (!y.enabled && x.enabled && d.x == 0.) {
                // GPUI may already have redirected vertical input to x.
                d.x += d.y;
                d.y = 0.
            }
            if mods & CONTROL_MODIFIER != 0 {
                if d.x != 0. {
                    d.x = x.viewport.copysign(d.x)
                }
                if d.y != 0. {
                    d.y = y.viewport.copysign(d.y)
                }
            }
        }
        if self.gesture && !self.axis_chosen {
            self.accumulated += d;
            let (dx, dy) = (self.accumulated.x.abs(), self.accumulated.y.abs());
            if dx.max(dy) >= 6. {
                if self.paged {
                    self.axes = if dx > dy { H } else { V }
                } else if dx > 2.5 * dy {
                    self.axes = H
                } else if dy > 2.5 * dx {
                    self.axes = V
                }
                self.axis_chosen = true;
                if self.paged {
                    d = self.accumulated;
                    if let Some(seed) = self.samples.front_mut() {
                        if !x.enabled || self.axes != H {
                            seed.position.x = self.drag.x
                        }
                        if !y.enabled || self.axes != V {
                            seed.position.y = self.drag.y
                        }
                    }
                }
            } else if self.paged {
                if self.samples.is_empty() && !self.coasting && !d.is_null() {
                    self.samples.push_back(Sample {
                        time,
                        position: self.drag - d,
                    })
                }
                return false;
            }
        }
        if !x.enabled || (self.gesture && self.axes & H == 0) {
            d.x = 0.
        }
        if !y.enabled || (self.gesture && self.axes & V == 0) {
            d.y = 0.
        }
        if d.is_null() {
            return self.gesture && self.consumed;
        }
        if self.gesture {
            if self.coasting {
                self.coasting = false;
                self.drag = self.current_drag();
                self.shown_drag = self.drag
            }
            if self.extrapolated && time - self.samples.back().unwrap().time > SAMPLE_MAX {
                self.drag = self.shown_drag;
                self.samples.push_back(Sample {
                    time: self.shown_time,
                    position: self.shown_drag,
                });
                self.extrapolated = false
            }
            if d.x != 0. {
                self.drag_axes |= H
            }
            if d.y != 0. {
                self.drag_axes |= V
            }
            let prev = self.content(self.drag);
            self.drag -= d;
            if !self.elastic {
                self.drag = p(x.bound(self.drag.x), y.bound(self.drag.y))
            }
            let next = self.content(self.drag);
            self.consumed |= !same(prev, next);
            self.add_sample(time);
            return self.consumed;
        }
        let prev = self.target.position;
        let next = p(x.bound(prev.x - d.x), y.bound(prev.y - d.y));
        self.target.position = next;
        let changed = !same(prev, next);
        if wheel && changed {
            self.wheel_until = Some(now + WHEEL_STEP)
        }
        if self.coasting {
            self.coast = next
        }
        self.consumed |= changed;
        changed
    }
    fn release(&mut self, time: f64) {
        self.gesture = false;
        if self.paged && !self.consumed {
            if !self.coasting {
                self.samples.clear()
            }
            return;
        }
        let Some(&last) = self.samples.back() else {
            self.velocity = Default::default();
            if !self.coasting {
                self.start_coast(self.position(), time)
            }
            return;
        };
        self.velocity = if time - last.time > VELOCITY_TIMEOUT {
            Default::default()
        } else {
            self.flick()
        };
        if !self.velocity.is_null() {
            self.start_coast(self.content(last.position), last.time)
        } else if self.extrapolated {
            self.samples.clear();
            self.start_coast(self.content(self.shown_drag), self.shown_time.max(time))
        } else {
            self.start_coast(self.content(last.position), last.time.max(time))
        }
    }
    fn start_coast(&mut self, pos: PointF, time: f64) {
        let t = self.target;
        self.coast = pos;
        self.coast_time = time;
        if self.paged {
            self.snap_target = p(
                page(pos.x, self.velocity.x, t.horizontal),
                page(pos.y, self.velocity.y, t.vertical),
            );
            let snap = |from: f64, to: f64, v: f64, a: Axis| {
                let d = (to - from).abs();
                let mut duration = SNAP + SNAP_PAGE * (d / a.viewport).min(1.);
                if a.enabled && (to - from) * v < 0. {
                    let u = self.unbounded(from, a);
                    return (
                        duration,
                        v * (self.drag_position(u + 0.5, a) - self.drag_position(u - 0.5, a)),
                    );
                }
                if (to - from) * v > 0. {
                    duration = duration.min(3000. * d / v.abs()).max(MIN_SNAP)
                }
                if d == 0. {
                    duration = 0.
                }
                (
                    duration,
                    if duration > 0. {
                        3000. * (to - from) / duration
                    } else {
                        0.
                    },
                )
            };
            let (dx, vx) = snap(pos.x, self.snap_target.x, self.velocity.x, t.horizontal);
            let (dy, vy) = snap(pos.y, self.snap_target.y, self.velocity.y, t.vertical);
            self.snap_duration = p(dx, dy);
            self.snap_velocity = p(vx, vy);
            self.coasting = !same(pos, self.snap_target)
                || !self.snap_velocity.is_null()
                || !same(pos, t.position)
        } else {
            self.coasting = !self.velocity.is_null()
                || !same(pos, t.position)
                || pos.x != t.horizontal.bound(pos.x)
                || pos.y != t.vertical.bound(pos.y)
        }
        if self.coasting {
            self.frame_requested = true
        } else {
            self.samples.clear()
        }
    }
    pub fn tick(&mut self, frame_ms: f64) {
        self.expire_wheel(frame_ms);
        self.frame_requested = false;
        self.advance(frame_ms)
    }
    fn advance(&mut self, frame: f64) {
        let time = frame - RESAMPLE_LATENCY;
        if !self.is_active() {
            return;
        }
        if time < self.shown_time {
            self.frame_requested = true;
            return;
        }
        let (next, pending) = if self.gesture && !self.coasting {
            if self.samples.is_empty() {
                return;
            }
            let (d, e) = self.resample(time, true);
            self.shown_drag = d;
            self.extrapolated = e;
            (self.content(d), time < self.samples.back().unwrap().time)
        } else if self.coasting && time < self.coast_time {
            (
                if self.samples.is_empty() {
                    self.position()
                } else {
                    self.content(self.resample(time, false).0)
                },
                true,
            )
        } else if self.coasting && self.paged {
            let elapsed = time - self.coast_time;
            let eased = |from: f64, to: f64, v: f64, d: f64| {
                if elapsed >= d {
                    return to;
                }
                let progress = elapsed / d;
                let r = 1. - progress;
                to + (from - to) * (1. + 2. * progress) * r * r + v * d / 1000. * progress * r * r
            };
            let next = p(
                eased(
                    self.coast.x,
                    self.snap_target.x,
                    self.snap_velocity.x,
                    self.snap_duration.x,
                ),
                eased(
                    self.coast.y,
                    self.snap_target.y,
                    self.snap_velocity.y,
                    self.snap_duration.y,
                ),
            );
            if elapsed >= self.snap_duration.x.max(self.snap_duration.y) {
                self.coasting = false;
                self.samples.clear()
            }
            (next, self.coasting)
        } else if self.coasting {
            let t = self.target;
            let sec = (time - self.coast_time) / 1000.;
            advance_axis(
                &mut self.coast.x,
                &mut self.velocity.x,
                t.horizontal,
                sec,
                self.elastic,
            );
            advance_axis(
                &mut self.coast.y,
                &mut self.velocity.y,
                t.vertical,
                sec,
                self.elastic,
            );
            self.coast_time = time;
            let n = self.coast;
            if self.velocity.is_null()
                && n.x >= t.horizontal.minimum
                && n.x <= t.horizontal.maximum
                && n.y >= t.vertical.minimum
                && n.y <= t.vertical.maximum
            {
                self.coasting = false;
                self.samples.clear()
            }
            (n, self.coasting)
        } else {
            return;
        };
        self.shown_time = time;
        let changed = !same(next, self.target.position);
        self.target.position = next;
        if changed || pending {
            self.frame_requested = true
        }
    }
}
fn page(pos: f64, v: f64, a: Axis) -> f64 {
    if !a.enabled || a.viewport <= 0. {
        return pos;
    }
    let n = (pos - a.minimum) / a.viewport;
    let target = if v > PAGE_FLICK {
        n.floor() + 1.
    } else if v < -PAGE_FLICK {
        n.ceil() - 1.
    } else {
        n.round()
    };
    a.bound(a.minimum + target * a.viewport)
}
fn advance_axis(pos: &mut f64, v: &mut f64, a: Axis, sec: f64, elastic: bool) {
    let edge = a.bound(*pos);
    if !a.enabled || (!elastic && edge != *pos) {
        *pos = edge;
        *v = 0.;
        return;
    }
    if edge != *pos {
        let offset = *pos - edge;
        let coef = *v + SPRING * offset;
        let decay = (-SPRING * sec).exp();
        *pos = edge + (offset + coef * sec) * decay;
        *v = (*v - SPRING * coef * sec) * decay;
        if (*pos - edge).abs() < 0.5 && v.abs() < STOP_SPEED {
            *pos = edge;
            *v = 0.
        }
    } else {
        let initial_pos = *pos;
        let initial_v = *v;
        let decay = (-FRICTION * sec).exp();
        *pos += *v * (1. - decay) / FRICTION;
        *v *= decay;
        let limit = a.bound(*pos);
        if limit != *pos {
            if elastic {
                let cross = (-((-(limit - initial_pos) * FRICTION / initial_v).ln_1p())) / FRICTION;
                let rem = (sec - cross).max(0.);
                let ev = initial_v * (-FRICTION * cross).exp();
                let sd = (-SPRING * rem).exp();
                *pos = limit + ev * rem * sd;
                *v = ev * (1. - SPRING * rem) * sd
            } else {
                *pos = limit;
                *v = 0.
            }
        } else if v.abs() < STOP_SPEED {
            *v = 0.
        }
    }
}
