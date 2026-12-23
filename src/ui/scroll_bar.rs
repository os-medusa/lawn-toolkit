// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Thumb geometry, interaction and visibility from Cutefish `ui/scroll_bar`.

use super::geometry::{PointF, RectF};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// Retained scroll bar state. Coordinates are local to the full 8 px strip.
/// The scroll view, not the bar, clamps page requests to the content.
pub struct ScrollBar {
    orientation: Orientation,
    viewport: f64,
    content: f64,
    position: f64,
    moving: bool,
    always_shown: bool,
    dark_mode: Option<bool>,
    hovered: bool,
    dragging: bool,
    drag_offset: f64,
    start_padding: f64,
    end_padding: f64,
    opacity: f64,
    fade_from: f64,
    fade_to: f64,
    fade_start: Option<Instant>,
    hide_at: Option<Instant>,
}

impl ScrollBar {
    pub const THICKNESS: f64 = 8.0;
    pub const INSET: f64 = 1.0;
    const MINIMUM_HANDLE_LENGTH: f64 = 32.0;
    const FADE_DURATION: Duration = Duration::from_millis(250);
    const HIDE_DELAY: Duration = Duration::from_millis(1000);

    pub fn new(orientation: Orientation) -> Self {
        Self {
            orientation,
            viewport: 0.0,
            content: 0.0,
            position: 0.0,
            moving: false,
            always_shown: false,
            dark_mode: None,
            hovered: false,
            dragging: false,
            drag_offset: 0.0,
            start_padding: Self::INSET,
            end_padding: Self::INSET,
            opacity: 0.0,
            fade_from: 0.0,
            fade_to: 0.0,
            fade_start: None,
            hide_at: None,
        }
    }
    pub fn orientation(&self) -> Orientation {
        self.orientation
    }
    pub fn set_range(&mut self, viewport: f64, content: f64, position: f64) {
        self.viewport = viewport;
        self.content = content;
        self.position = position;
    }
    pub fn set_padding(&mut self, start: f64, end: f64) {
        self.start_padding = start;
        self.end_padding = end;
    }
    pub fn corner_padding(radius: f64) -> f64 {
        Self::INSET.max(radius - Self::THICKNESS / 2.0 + Self::INSET)
    }
    pub fn is_needed(&self) -> bool {
        self.content > self.viewport
    }
    pub fn set_always_shown(&mut self, shown: bool) {
        self.always_shown = shown;
    }
    pub fn set_moving(&mut self, moving: bool) {
        self.moving = moving;
    }
    pub fn set_dark_mode(&mut self, dark: Option<bool>) {
        self.dark_mode = dark;
    }
    pub fn dark_mode(&self) -> Option<bool> {
        self.dark_mode
    }
    pub fn position(&self) -> f64 {
        self.position
    }
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
    pub fn opacity(&self) -> f64 {
        self.opacity
    }
    pub fn is_fading(&self) -> bool {
        self.fade_start.is_some()
    }
    pub fn hide_deadline(&self) -> Option<Instant> {
        self.hide_at
    }

    pub fn track_length(&self, length: f64) -> f64 {
        (length - self.start_padding - self.end_padding).max(0.0)
    }
    pub fn handle_length(&self, length: f64) -> f64 {
        let track = self.track_length(length);
        if self.content <= 0.0 {
            return track;
        }
        track.min(Self::MINIMUM_HANDLE_LENGTH.max(track * self.viewport / self.content))
    }
    pub fn handle_start(&self, length: f64) -> f64 {
        let range = self.content - self.viewport;
        let fraction = if range > 0.0 {
            (self.position / range).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.start_padding + (self.track_length(length) - self.handle_length(length)) * fraction
    }
    pub fn handle_rect(&self, length: f64) -> RectF {
        let start = self.handle_start(length);
        let len = self.handle_length(length);
        let width = Self::THICKNESS - 2.0 * Self::INSET;
        match self.orientation {
            Orientation::Vertical => RectF {
                x: Self::INSET,
                y: start,
                width,
                height: len,
            },
            Orientation::Horizontal => RectF {
                x: start,
                y: Self::INSET,
                width: len,
                height: width,
            },
        }
    }
    fn along(&self, point: PointF) -> f64 {
        match self.orientation {
            Orientation::Vertical => point.y,
            Orientation::Horizontal => point.x,
        }
    }
    pub fn hovered(&self) -> bool {
        self.hovered
    }
    pub fn pointer_enter(&mut self) {
        self.hovered = true;
    }
    pub fn pointer_leave(&mut self) {
        self.hovered = false;
    }
    pub fn pointer_press(&mut self, point: PointF, left_button: bool, length: f64) -> Option<f64> {
        if !left_button || !self.is_needed() {
            return None;
        }
        let point = self.along(point);
        let start = self.handle_start(length);
        if point >= start && point < start + self.handle_length(length) {
            self.dragging = true;
            self.drag_offset = point - start;
            None
        } else {
            Some(
                self.position
                    + if point < start {
                        -self.viewport
                    } else {
                        self.viewport
                    },
            )
        }
    }
    pub fn pointer_move(&self, point: PointF, length: f64) -> Option<f64> {
        if !self.dragging {
            return None;
        }
        let travel = self.track_length(length) - self.handle_length(length);
        if travel <= 0.0 {
            return None;
        }
        let fraction = (self.along(point) - self.drag_offset - self.start_padding) / travel;
        Some(fraction.clamp(0.0, 1.0) * (self.content - self.viewport))
    }
    pub fn pointer_release(&mut self) {
        self.dragging = false;
    }
    fn fade_to(&mut self, target: f64, now: Instant) {
        if self.fade_to == target && (self.opacity == target || self.fade_start.is_some()) {
            return;
        }
        self.fade_from = self.opacity;
        self.fade_to = target;
        self.fade_start = Some(now);
    }
    fn sample_fade(&mut self, now: Instant) {
        if let Some(start) = self.fade_start {
            let progress = (now.saturating_duration_since(start).as_secs_f64()
                / Self::FADE_DURATION.as_secs_f64())
            .min(1.0);
            self.opacity = self.fade_from + (self.fade_to - self.fade_from) * progress;
            if progress >= 1.0 {
                self.opacity = self.fade_to;
                self.fade_start = None;
            }
        }
    }
    /// Update the same delayed linear fade as the original. The adapter drives
    /// this from GPUI frames plus a single native timer for the idle period.
    pub fn update_shown(&mut self, now: Instant) {
        self.sample_fade(now);
        if self.is_needed() && (self.always_shown || self.moving || self.hovered || self.dragging) {
            self.hide_at = None;
            self.fade_to(1.0, now);
        } else if let Some(hide_at) = self.hide_at {
            if now >= hide_at {
                self.hide_at = None;
                self.fade_to(0.0, hide_at);
                self.sample_fade(now);
            }
        } else if self.opacity > 0.0 && self.fade_to != 0.0 {
            self.hide_at = Some(now + Self::HIDE_DELAY);
        }
    }
}
