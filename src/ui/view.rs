// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original local geometry, size and property rules. The native entity's only
//! child list is the list rendered by GPUI, not an independent compositor.
pub use super::cell_layout::{Alignment, LayoutHints};
use super::{
    event::CursorShape,
    geometry::{PointF, RectF, SizeF, Transform},
    touch::TouchBehavior,
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLayoutMode {
    pub scale: f64,
    pub hinted: bool,
}
impl Default for TextLayoutMode {
    fn default() -> Self {
        Self {
            scale: 1.,
            hinted: true,
        }
    }
}
#[derive(Clone, Debug)]
pub struct ViewProperties {
    pub name: String,
    pub geometry: RectF,
    pub size_hint: SizeF,
    pub layout_hints: LayoutHints,
    pub visible: bool,
    pub enabled: bool,
    pub clips_children: bool,
    pub child_clip_radius: f64,
    pub opacity: f64,
    pub transform: Transform,
    pub click_focus_only: bool,
    pub tracks_hover: bool,
    pub accepts_pointer: bool,
    pub accepts_focus: bool,
    pub moves_window: bool,
    pub accepts_text_input: bool,
    pub cursor: CursorShape,
    pub touch_behavior: TouchBehavior,
    pub text_layout_mode: Option<TextLayoutMode>,
}
impl Default for ViewProperties {
    fn default() -> Self {
        Self {
            name: Default::default(),
            geometry: Default::default(),
            size_hint: Default::default(),
            layout_hints: Default::default(),
            visible: true,
            enabled: true,
            clips_children: false,
            child_clip_radius: 0.,
            opacity: 1.,
            transform: Default::default(),
            click_focus_only: false,
            tracks_hover: false,
            accepts_pointer: false,
            accepts_focus: false,
            moves_window: false,
            accepts_text_input: false,
            cursor: Default::default(),
            touch_behavior: Default::default(),
            text_layout_mode: None,
        }
    }
}
impl ViewProperties {
    pub fn local_rect(&self) -> RectF {
        RectF {
            x: 0.,
            y: 0.,
            width: self.geometry.width,
            height: self.geometry.height,
        }
    }
    pub fn preferred_size(&self) -> SizeF {
        let h = &self.layout_hints;
        SizeF {
            width: if h.preferred_width >= 0. {
                h.preferred_width
            } else {
                self.size_hint.width
            },
            height: if h.preferred_height >= 0. {
                h.preferred_height
            } else {
                self.size_hint.height
            },
        }
    }
    pub fn effective_touch_behavior(&self) -> TouchBehavior {
        self.touch_behavior
            .effective(self.moves_window, self.accepts_text_input)
    }
    fn centre(&self) -> PointF {
        PointF {
            x: self.geometry.x + self.geometry.width / 2.,
            y: self.geometry.y + self.geometry.height / 2.,
        }
    }
    pub fn map_to_parent(&self, p: PointF) -> PointF {
        let point = p + self.geometry.top_left();
        if self.transform.is_identity() {
            point
        } else {
            let c = self.centre();
            c + self.transform.translation + (point - c) * self.transform.scale
        }
    }
    pub fn map_from_parent(&self, p: PointF) -> PointF {
        let point = if self.transform.is_identity() {
            p
        } else {
            let c = self.centre();
            c + (p - c - self.transform.translation) / self.transform.scale
        };
        point - self.geometry.top_left()
    }
}
#[cfg(feature = "gpui-fast")]
#[path = "view_native.rs"]
mod native;
#[cfg(feature = "gpui-fast")]
pub use native::{View, ViewEvent};
