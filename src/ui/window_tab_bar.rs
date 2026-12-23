// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Resting document-tab state and layout from ui/window_tab_bar.{h,cpp}.
//! Unlike SegmentedControl's Tabs style, this is **not a GPUI view yet**.
//! Animated dragging, inline rename, ghost tabs and window integration
//! require the original tab/view/window interaction, and are not simulated.
use super::geometry::{Margins, PointF, RectF, SizeF};

struct Tab {
    title: String,
    modified: bool,
}

pub struct WindowTabBar {
    tabs: Vec<Tab>,
    current: usize,
    minimum_tab_width: f64,
    maximum_tab_width: f64,
    track_insets: Margins,
    bounds: SizeF,
    scroll_x: f64,
}
impl Default for WindowTabBar {
    fn default() -> Self {
        Self::new()
    }
}
impl WindowTabBar {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            current: 0,
            minimum_tab_width: 140.0,
            maximum_tab_width: 220.0,
            track_insets: Margins::default(),
            bounds: SizeF::default(),
            scroll_x: 0.0,
        }
    }
    pub fn count(&self) -> usize {
        self.tabs.len()
    }
    pub fn current_index(&self) -> usize {
        self.current
    }
    pub fn tab_title(&self, index: usize) -> &str {
        self.tabs.get(index).map_or("", |t| &t.title)
    }
    pub fn tab_modified(&self, index: usize) -> bool {
        self.tabs.get(index).is_some_and(|t| t.modified)
    }
    pub fn set_tab_title(&mut self, index: usize, title: String) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.title = title;
        }
    }
    pub fn set_tab_modified(&mut self, index: usize, modified: bool) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.modified = modified;
        }
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: 0.0,
            height: 30.0,
        }
    }
    pub fn insert_tab(&mut self, index: i32, title: String) {
        let index = (index.max(0) as usize).min(self.count());
        self.tabs.insert(
            index,
            Tab {
                title,
                modified: false,
            },
        );
        if self.current >= index && self.count() > 1 {
            self.current += 1;
        }
    }
    pub fn remove_tab(&mut self, index: usize) {
        if index >= self.count() {
            return;
        }
        self.tabs.remove(index);
        if self.current > index || (self.current == index && self.current >= self.count()) {
            self.current = self.current.saturating_sub(1);
        }
    }
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.count() || to >= self.count() || from == to {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if self.current == from {
            self.current = to;
        } else if from < self.current && to >= self.current {
            self.current -= 1;
        } else if from > self.current && to <= self.current {
            self.current += 1;
        }
    }
    pub fn set_current_index(&mut self, index: usize) {
        if index >= self.count() {
            return;
        }
        self.current = index;
        self.ensure_visible(index);
    }
    pub fn set_tab_width_range(&mut self, minimum: f64, maximum: f64) {
        self.minimum_tab_width = minimum;
        self.maximum_tab_width = maximum;
    }
    pub fn set_track_insets(&mut self, insets: Margins) {
        self.track_insets = insets;
    }
    fn viewport_width(&self) -> f64 {
        (self.bounds.width - self.track_insets.horizontal()).max(0.0)
    }
    pub fn tab_width(&self) -> f64 {
        if self.count() == 0 {
            return 0.0;
        }
        let mut each = self.viewport_width() / self.count() as f64;
        if self.maximum_tab_width > 0.0 {
            each = each.min(self.maximum_tab_width);
        }
        each.max(self.minimum_tab_width)
    }
    pub fn track_width(&self) -> f64 {
        self.tab_width() * self.count() as f64
    }
    pub fn tab_rect(&self, index: usize) -> RectF {
        if index >= self.count() {
            return RectF::default();
        }
        let width = self.tab_width();
        RectF {
            x: self.track_insets.left + index as f64 * width - self.scroll_x,
            y: self.track_insets.top,
            width,
            height: (self.bounds.height - self.track_insets.vertical()).max(0.0),
        }
    }
    pub fn index_at_position(&self, position: PointF) -> Option<usize> {
        (0..self.count()).find(|&i| self.tab_rect(i).contains(position))
    }
    pub fn layout(&mut self, bounds: SizeF) {
        let changed = bounds.width != self.bounds.width;
        self.bounds = bounds;
        self.set_scroll(self.scroll_x);
        if changed {
            self.ensure_visible(self.current);
        }
    }
    fn set_scroll(&mut self, x: f64) {
        self.scroll_x = x.clamp(0.0, (self.track_width() - self.viewport_width()).max(0.0));
    }
    fn ensure_visible(&mut self, index: usize) {
        if index >= self.count() {
            return;
        }
        let width = self.tab_width();
        let left = index as f64 * width;
        let viewport = self.viewport_width();
        if left < self.scroll_x {
            self.set_scroll(left);
        } else if left + width > self.scroll_x + viewport {
            self.set_scroll(left + width - viewport);
        }
    }
    /// Scroll deltas are in Cutefish logical pixels. The larger axis wins.
    pub fn scroll(&mut self, dx: f64, dy: f64) -> bool {
        if self.track_width() <= self.viewport_width() {
            return false;
        }
        self.set_scroll(self.scroll_x + if dx.abs() > dy.abs() { dx } else { dy });
        true
    }
}
