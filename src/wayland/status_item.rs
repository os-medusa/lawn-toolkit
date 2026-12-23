// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Compositor-configured status item. This module does not assign a new role to a GPUI window.
use super::shell_surface::{CommitChanges, Configure, ShellSurfaceState};
use crate::ui::geometry::RectF;
pub use crate::ui::popup_placement::{PopupAnchor, PopupPlacement};
pub struct StatusItem {
    width: f64,
    height: f64,
    maximum_width: i32,
    highlighted: bool,
    dark: bool,
    foreground_argb: u32,
    screen: RectF,
    pending: ShellSurfaceState,
}
impl Default for StatusItem {
    fn default() -> Self {
        Self {
            width: 24.,
            height: 24.,
            maximum_width: 0,
            highlighted: false,
            dark: false,
            foreground_argb: 0xd9000000,
            screen: RectF::default(),
            pending: Default::default(),
        }
    }
}
impl StatusItem {
    pub fn width(&self) -> f64 {
        self.width
    }
    pub fn height(&self) -> f64 {
        self.height
    }
    pub fn maximum_width(&self) -> i32 {
        self.maximum_width
    }
    pub fn is_highlighted(&self) -> bool {
        self.highlighted
    }
    pub fn dark_appearance(&self) -> bool {
        self.dark
    }
    pub fn foreground_argb(&self) -> u32 {
        self.foreground_argb
    }
    pub fn screen_rect(&self) -> RectF {
        self.screen
    }
    pub fn set_width(&mut self, width: f64) {
        self.width = width.round().max(1.)
    }
    /// Returns the configure and whether the bar's maximum width changed.
    pub fn configure(&mut self, serial: u32, height: i32, max_width: i32) -> (Configure, bool) {
        let changed = self.maximum_width != max_width;
        self.maximum_width = max_width;
        if height > 0 {
            self.height = f64::from(height)
        }
        (self.pending.status_item_configure(serial, height), changed)
    }
    pub fn prepare_commit(&mut self) -> CommitChanges {
        self.pending
            .prepare_commit(self.width as i32, self.height as i32, false)
    }
    pub fn appearance(&mut self, dark: bool, foreground_argb: u32) -> bool {
        let changed = self.dark != dark || self.foreground_argb != foreground_argb;
        self.dark = dark;
        self.foreground_argb = foreground_argb;
        changed
    }
    pub fn highlight(&mut self, highlighted: bool) -> bool {
        let changed = self.highlighted != highlighted;
        self.highlighted = highlighted;
        changed
    }
    pub fn placed(&mut self, rect: RectF) -> bool {
        let changed = self.screen != rect;
        self.screen = rect;
        changed
    }
    pub fn popup_placement(&self, gap: f64) -> PopupPlacement {
        PopupPlacement {
            anchor_rect: RectF {
                x: 0.,
                y: 0.,
                width: self.width,
                height: self.height,
            },
            offset: crate::ui::geometry::PointF { x: 0., y: gap },
            anchor: PopupAnchor::Bottom,
            gravity: PopupAnchor::Bottom,
            flip_y: false,
            flip_x: true,
            slide: true,
            resize: false,
        }
    }
}
