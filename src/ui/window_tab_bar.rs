//! Document tab strip from ui/window_tab_bar.{h,cpp}. The application owns
//! the documents: close, move, detach and rename are requests, not mutations.
use super::{
    color_mixer::ColorRecipe,
    geometry::{Margins, PointF, RectF, SizeF},
};

#[cfg(feature = "gpui-fast")]
#[path = "window_tab_bar_view.rs"]
mod native;

#[derive(Clone, Debug, PartialEq)]
pub enum WindowTabEvent {
    CurrentChanged(usize),
    CloseRequested(usize),
    MoveRequested(usize, usize),
    DetachRequested(usize, PointF),
    RenameRequested(usize, String),
    ContextMenuRequested(usize, PointF),
}

#[derive(Clone, Copy, Default)]
struct Tween {
    from: f64,
    to: f64,
    start: f64,
    duration: f64,
    active: bool,
}
impl Tween {
    fn value(&self, t: f64) -> f64 {
        if self.duration <= 0. || t >= self.start + self.duration {
            return self.to;
        }
        let u = 1. - ((t - self.start) / self.duration).clamp(0., 1.);
        self.from + (self.to - self.from) * (1. - u * u * u)
    }
    fn set(&mut self, to: f64, duration: f64, t: f64) {
        *self = Self {
            from: self.value(t),
            to,
            start: t,
            duration,
            active: true,
        };
    }
    fn running(&self, t: f64) -> bool {
        self.active && t < self.start + self.duration
    }
}

struct Tab {
    id: u64,
    title: String,
    modified: bool,
    slot: f64,
    shift: Tween,
    landing: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TabPointerButton {
    Left,
    Middle,
    Right,
}
#[derive(Clone, Copy)]
struct Press {
    id: u64,
    button: TabPointerButton,
    close: bool,
    start: PointF,
    dragging: bool,
    detached: bool,
}

pub struct WindowTabBar {
    tabs: Vec<Tab>,
    current: usize,
    next_id: u64,
    minimum_tab_width: f64,
    maximum_tab_width: f64,
    track_insets: Margins,
    bounds: SizeF,
    scroll_x: f64,
    dark_mode: Option<bool>,
    text_color: Option<ColorRecipe>,
    pressed_feedback: bool,
    lone_tab_draggable: bool,
    spring_load: Option<usize>,
    hovered: Option<usize>,
    over_close: bool,
    press: Option<Press>,
    drag: Option<usize>,
    drop_index: usize,
    drag_x: f64,
    pointer_x: f64,
    grab_offset: f64,
    leaving: Option<usize>,
    editing: Option<u64>,
    incoming: Option<(String, f64)>,
    arrival: Option<f64>,
    slot_width: Tween,
    track: Tween,
    drag_lag: Tween,
    now: f64,
    settle_until: f64,
    last_tick: Option<f64>,
    #[cfg(feature = "gpui-fast")]
    native: native::State,
}
impl Default for WindowTabBar {
    fn default() -> Self {
        Self::new()
    }
}
impl WindowTabBar {
    pub fn new() -> Self {
        Self {
            tabs: vec![],
            current: 0,
            next_id: 0,
            minimum_tab_width: 140.,
            maximum_tab_width: 220.,
            track_insets: Margins::default(),
            bounds: SizeF::default(),
            scroll_x: 0.,
            dark_mode: None,
            text_color: None,
            pressed_feedback: false,
            lone_tab_draggable: true,
            spring_load: None,
            hovered: None,
            over_close: false,
            press: None,
            drag: None,
            drop_index: 0,
            drag_x: 0.,
            pointer_x: 0.,
            grab_offset: 0.,
            leaving: None,
            editing: None,
            incoming: None,
            arrival: None,
            slot_width: Tween::default(),
            track: Tween::default(),
            drag_lag: Tween::default(),
            now: 0.,
            settle_until: 0.,
            last_tick: None,
            #[cfg(feature = "gpui-fast")]
            native: Default::default(),
        }
    }
    pub fn count(&self) -> usize {
        self.tabs.len()
    }
    pub fn current_index(&self) -> usize {
        self.current
    }
    pub fn tab_title(&self, i: usize) -> &str {
        self.tabs.get(i).map_or("", |t| &t.title)
    }
    pub fn tab_modified(&self, i: usize) -> bool {
        self.tabs.get(i).is_some_and(|t| t.modified)
    }
    pub fn set_tab_title(&mut self, i: usize, title: String) {
        if let Some(t) = self.tabs.get_mut(i) {
            t.title = title;
        }
    }
    pub fn set_tab_modified(&mut self, i: usize, modified: bool) {
        if let Some(t) = self.tabs.get_mut(i) {
            t.modified = modified;
        }
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: 0.,
            height: 30.,
        }
    }
    fn index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }
    fn sliding(&self) -> bool {
        self.drag.is_some() || self.incoming.is_some() || self.now < self.settle_until
    }
    fn restart_settle(&mut self) {
        self.settle_until = self.now + 150.;
    }
    fn slots(&self) -> usize {
        self.count() + usize::from(self.incoming.is_some()) - usize::from(self.leaving.is_some())
    }
    fn slot_for(&self, i: usize) -> f64 {
        if let Some(at) = self.incoming_index() {
            return (i + usize::from(i >= at)) as f64;
        }
        if let Some(at) = self.leaving {
            return (i - usize::from(i > at)) as f64;
        }
        if let Some(at) = self.drag
            && i != at
        {
            let without = i - usize::from(i > at);
            return (without + usize::from(without >= self.drop_index)) as f64;
        }
        i as f64
    }
    fn update_slots(&mut self) {
        let width = self.tab_width();
        let track = self.content_width();
        let sliding = self.sliding();
        for (t, value) in [(&mut self.slot_width, width), (&mut self.track, track)] {
            if t.to != value {
                t.set(value, if sliding && t.active { 150. } else { 0. }, self.now);
            }
        }
        for i in 0..self.count() {
            let slot = self.slot_for(i);
            let tab = &mut self.tabs[i];
            if slot != tab.slot {
                let drawn = tab.slot + tab.shift.value(self.now);
                tab.slot = slot;
                tab.shift = if sliding {
                    Tween {
                        from: drawn - slot,
                        to: 0.,
                        start: self.now,
                        duration: 150.,
                        active: true,
                    }
                } else {
                    tab.landing = false;
                    Tween::default()
                };
            }
        }
    }
    pub fn insert_tab(&mut self, index: i32, title: String) {
        let i = (index.max(0) as usize).min(self.count());
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.insert(
            i,
            Tab {
                id,
                title,
                modified: false,
                slot: 0.,
                shift: Tween::default(),
                landing: false,
            },
        );
        if self.current >= i && self.count() > 1 {
            self.current += 1;
        }
        if let Some(leaving) = &mut self.leaving
            && *leaving >= i
        {
            *leaving += 1;
        }
        if let Some(drag) = &mut self.drag
            && *drag >= i
        {
            *drag += 1;
            self.drop_index = (self.drop_index + 1).min(self.count() - 1);
        }
        let slot = self.slot_for(i);
        self.tabs[i].slot = slot;
        if let Some(from) = self.arrival.take() {
            self.tabs[i].landing = true;
            self.tabs[i].shift = Tween {
                from: from - slot,
                to: 0.,
                start: self.now,
                duration: 150.,
                active: true,
            };
        }
        self.update_slots();
    }
    pub fn remove_tab(&mut self, i: usize) {
        if i >= self.count() {
            return;
        }
        let tab = self.tabs.remove(i);
        if self.editing == Some(tab.id) {
            self.editing = None;
        }
        if self.press.is_some_and(|p| p.id == tab.id) {
            self.press = None;
        }
        if self.current > i || (self.current == i && self.current >= self.count()) {
            self.current = self.current.saturating_sub(1);
        }
        if let Some(l) = self.leaving {
            self.leaving = if l == i {
                None
            } else {
                Some(l - usize::from(l > i))
            };
        }
        if let Some(d) = self.drag {
            self.drag = if d == i {
                None
            } else {
                Some(d - usize::from(d > i))
            };
            self.drop_index = self
                .drop_index
                .saturating_sub(usize::from(d > i))
                .min(self.count().saturating_sub(1));
        }
        self.update_slots();
    }
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.count() || to >= self.count() || from == to {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        // Every document-owned index must follow the same permutation.
        // A captured press stores a stable tab ID, but its animated drag
        // and detaching slot also need remapping as the app changes order.
        let remap = |index| {
            if index == from {
                to
            } else if from < index && to >= index {
                index - 1
            } else if from > index && to <= index {
                index + 1
            } else {
                index
            }
        };
        self.current = remap(self.current);
        self.drag = self.drag.map(remap);
        self.leaving = self.leaving.map(remap);
        self.update_slots();
    }
    pub fn set_current_index(&mut self, i: usize) {
        if i < self.count() {
            self.current = i;
            if self.drag.is_none() {
                self.ensure_visible(i);
            }
            self.update_slots();
        }
    }
    pub fn set_tab_width_range(&mut self, min: f64, max: f64) {
        self.minimum_tab_width = min;
        self.maximum_tab_width = max;
        self.update_slots();
    }
    pub fn set_track_insets(&mut self, m: Margins) {
        self.track_insets = m;
        self.update_slots();
    }
    pub fn set_dark_mode(&mut self, dark: Option<bool>) {
        self.dark_mode = dark;
    }
    pub fn set_text_color(&mut self, color: Option<ColorRecipe>) {
        self.text_color = color;
    }
    pub fn set_pressed_feedback(&mut self, b: bool) {
        self.pressed_feedback = b;
    }
    pub fn set_lone_tab_draggable(&mut self, b: bool) {
        self.lone_tab_draggable = b;
    }
    pub fn set_spring_load_index(&mut self, i: Option<usize>) {
        self.spring_load = i;
    }
    fn viewport_width(&self) -> f64 {
        (self.bounds.width - self.track_insets.horizontal()).max(0.)
    }
    pub fn tab_width(&self) -> f64 {
        if self.slots() == 0 {
            return 0.;
        }
        let mut each = self.viewport_width() / self.slots() as f64;
        if self.maximum_tab_width > 0. {
            each = each.min(self.maximum_tab_width);
        }
        each.max(self.minimum_tab_width)
    }
    fn content_width(&self) -> f64 {
        self.tab_width() * self.slots() as f64
    }
    pub fn track_width(&self) -> f64 {
        if self.sliding() {
            self.track.value(self.now)
        } else {
            self.content_width()
        }
    }
    pub fn tab_rect(&self, i: usize) -> RectF {
        let Some(t) = self.tabs.get(i) else {
            return RectF::default();
        };
        let width = self.slot_width.value(self.now);
        let x = if self.drag == Some(i) {
            self.drag_x + self.drag_lag.value(self.now)
        } else {
            (t.slot + t.shift.value(self.now)) * width
        };
        RectF {
            x: self.track_insets.left + x - self.scroll_x,
            y: self.track_insets.top,
            width,
            height: (self.bounds.height - self.track_insets.vertical()).max(0.),
        }
    }
    pub fn index_at_position(&self, p: PointF) -> Option<usize> {
        (0..self.count()).find(|&i| self.leaving != Some(i) && self.tab_rect(i).contains(p))
    }
    pub fn layout(&mut self, b: SizeF) {
        let changed = b.width != self.bounds.width;
        self.bounds = b;
        self.set_scroll(self.scroll_x);
        if changed && self.drag.is_none() {
            self.ensure_visible(self.current);
        }
        self.update_slots();
    }
    fn set_scroll(&mut self, x: f64) {
        self.scroll_x = x.clamp(0., (self.content_width() - self.viewport_width()).max(0.));
    }
    fn ensure_visible(&mut self, i: usize) {
        if i >= self.count() {
            return;
        }
        let w = self.tab_width();
        let left = i as f64 * w;
        let viewport = self.viewport_width();
        if left < self.scroll_x {
            self.set_scroll(left);
        } else if left + w > self.scroll_x + viewport {
            self.set_scroll(left + w - viewport);
        }
    }
    pub fn scroll(&mut self, dx: f64, dy: f64) -> bool {
        if self.content_width() <= self.viewport_width() || self.drag.is_some() {
            return false;
        }
        self.set_scroll(self.scroll_x + if dx.abs() > dy.abs() { dx } else { dy });
        true
    }

    pub fn start_rename(&mut self, i: usize) {
        if i < self.count() {
            self.editing = Some(self.tabs[i].id);
            self.ensure_visible(i);
            #[cfg(feature = "gpui-fast")]
            {
                self.native.editor = None;
            }
        }
    }
    pub fn begin_incoming(&mut self, title: String, x: f64) {
        self.restart_settle();
        self.incoming = Some((title, x));
        self.update_slots();
    }
    pub fn set_incoming_x(&mut self, x: f64) {
        if let Some((_, v)) = &mut self.incoming {
            *v = x;
            self.update_slots();
        }
    }
    pub fn incoming_index(&self) -> Option<usize> {
        self.incoming.as_ref().map(|(_, x)| {
            (((x - self.track_insets.left + self.scroll_x) / self.tab_width().max(1.) - 0.5).round()
                as isize)
                .clamp(0, self.count() as isize) as usize
        })
    }
    fn ghost_x(&self) -> f64 {
        let w = self.slot_width.value(self.now);
        self.incoming.as_ref().map_or(0., |(_, x)| {
            (x - self.track_insets.left + self.scroll_x - w / 2.)
                .clamp(0., (self.content_width() - w).max(0.))
                - self.scroll_x
        })
    }
    pub fn end_incoming(&mut self, dropped: bool) {
        if self.incoming.is_none() {
            return;
        }
        self.restart_settle();
        self.arrival = dropped
            .then(|| (self.ghost_x() + self.scroll_x) / self.slot_width.value(self.now).max(1.))
            .filter(|v| *v >= 0.);
        self.incoming = None;
        self.update_slots();
    }
    pub fn cancel_detach(&mut self) {
        if self.leaving.take().is_some() {
            self.restart_settle();
            self.update_slots();
        }
    }
    fn close_rect(&self, i: usize) -> RectF {
        let r = self.tab_rect(i);
        RectF {
            x: r.x + 8.,
            y: r.y + ((r.height - 16.) / 2.).round(),
            width: 16.,
            height: 16.,
        }
    }
    fn close_shown(&self, i: usize) -> bool {
        (self.current == i || self.hovered == Some(i))
            && self.drag.is_none()
            && self.editing != Some(self.tabs[i].id)
    }
    fn hover_at(&mut self, p: PointF, inside: bool) -> bool {
        let r = RectF {
            x: self.track_insets.left,
            y: self.track_insets.top,
            width: self.viewport_width(),
            height: (self.bounds.height - self.track_insets.vertical()).max(0.),
        };
        let i = (inside && r.contains(p))
            .then(|| self.index_at_position(p))
            .flatten();
        let close = i.is_some_and(|index| self.close_rect(index).contains(p));
        let changed = self.hovered != i || self.over_close != close;
        self.hovered = i;
        self.over_close = close;
        changed
    }
    /// Platform-neutral pointer entry point. Coordinates are local to the tab bar.
    pub fn pointer_press(&mut self, p: PointF, button: TabPointerButton) -> bool {
        // Preserve the original pointer owner until its matching release.
        if self.press.is_some() {
            return false;
        }
        self.hover_at(p, true);
        let Some(i) = self.hovered else { return false };
        if self.editing == Some(self.tabs[i].id) {
            return false;
        }
        let close = self.close_shown(i) && self.over_close;
        self.press = Some(Press {
            id: self.tabs[i].id,
            button,
            close,
            start: PointF {
                x: p.x - self.track_insets.left + self.scroll_x,
                y: p.y,
            },
            dragging: false,
            detached: false,
        });
        true
    }
    fn update_drag(&mut self, x: f64) {
        let w = self.tab_width();
        self.pointer_x = x;
        self.drag_x = (x + self.scroll_x - self.grab_offset).clamp(
            self.scroll_x,
            self.scroll_x + (self.viewport_width() - w).max(0.),
        );
        self.drop_index =
            ((self.drag_x / w.max(1.)).round() as usize).min(self.count().saturating_sub(1));
        self.update_slots();
    }
    /// A captured move; the window position is included in detach requests.
    pub fn pointer_move(&mut self, p: PointF, window_p: PointF) -> Vec<WindowTabEvent> {
        let mut events = vec![];
        let Some(mut press) = self.press else {
            return events;
        };
        let Some(i) = self.index(press.id) else {
            return events;
        };
        if press.button != TabPointerButton::Left
            || press.close
            || press.detached
            || self.editing == Some(press.id)
        {
            return events;
        }
        let x = p.x - self.track_insets.left + self.scroll_x;
        let held = self.count() == 1 && !self.lone_tab_draggable;
        if !press.dragging && ((x - press.start.x).abs() > 8. || (p.y - press.start.y).abs() > 8.) {
            press.dragging = true;
            if !held {
                self.restart_settle();
                self.grab_offset = press.start.x - i as f64 * self.tab_width();
                self.drag = Some(i);
                self.drop_index = i;
                if self.current != i {
                    self.current = i;
                    events.push(WindowTabEvent::CurrentChanged(i));
                }
                self.update_drag(press.start.x - self.scroll_x);
                self.drag_lag = Tween {
                    from: i as f64 * self.tab_width() - self.drag_x,
                    to: 0.,
                    start: self.now,
                    duration: 120.,
                    active: true,
                };
            }
        }
        if press.dragging {
            if p.y < -16. || p.y > self.bounds.height + 16. {
                press.dragging = false;
                press.detached = true;
                self.restart_settle();
                self.leaving = Some(i);
                self.drag = None;
                self.update_slots();
                events.push(WindowTabEvent::DetachRequested(i, window_p));
            } else if !held {
                self.update_drag(x - self.scroll_x);
            }
        }
        self.press = Some(press);
        events
    }
    /// Release can emit a request. The app owns the affected documents.
    pub fn pointer_release(
        &mut self,
        p: PointF,
        window_p: PointF,
        button: TabPointerButton,
    ) -> Option<WindowTabEvent> {
        if self.press?.button != button {
            return None;
        }
        let press = self.press.take()?;
        let i = self.index(press.id)?;
        if press.detached {
            self.cancel_detach();
            return None;
        }
        if press.dragging {
            let from = self.drag.take()?;
            let to = self.drop_index;
            self.restart_settle();
            let drawn = (self.drag_x + self.drag_lag.value(self.now))
                / self.slot_width.value(self.now).max(1.);
            self.tabs[i].landing = true;
            self.tabs[i].shift = Tween {
                from: drawn - self.tabs[i].slot,
                to: 0.,
                start: self.now,
                duration: 150.,
                active: true,
            };
            self.update_slots();
            return Some(WindowTabEvent::MoveRequested(from, to));
        }
        if !self.tab_rect(i).contains(p) {
            return None;
        }
        if press.close {
            return (button == TabPointerButton::Left && self.close_rect(i).contains(p))
                .then_some(WindowTabEvent::CloseRequested(i));
        }
        Some(match button {
            TabPointerButton::Left => {
                self.set_current_index(i);
                WindowTabEvent::CurrentChanged(i)
            }
            TabPointerButton::Right => WindowTabEvent::ContextMenuRequested(i, window_p),
            TabPointerButton::Middle => WindowTabEvent::CloseRequested(i),
        })
    }
    /// Sample Cutefish's frame time in milliseconds. Native views use GPUI's clock.
    pub fn tick(&mut self, ms: f64) -> bool {
        self.now = ms.max(self.now);
        let t = self.now;
        if self.drag.is_some() && self.content_width() > self.viewport_width() {
            let elapsed = self.last_tick.map_or(0., |last| t - last);
            let dx = if self.pointer_x < 24. {
                -8. / 30. * elapsed
            } else if self.pointer_x > self.viewport_width() - 24. {
                8. / 30. * elapsed
            } else {
                0.
            };
            if dx != 0. {
                self.set_scroll(self.scroll_x + dx);
                self.update_drag(self.pointer_x);
            }
        }
        let mut moving = self.sliding()
            || self.slot_width.running(t)
            || self.track.running(t)
            || self.drag_lag.running(t);
        for tab in &mut self.tabs {
            if tab.shift.running(t) {
                moving = true;
            } else {
                tab.landing = false;
            }
        }
        self.last_tick = moving.then_some(t);
        moving
    }
}
