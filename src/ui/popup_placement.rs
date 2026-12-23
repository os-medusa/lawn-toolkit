// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Popup and toplevel placement values from ui/window.h, in logical pixels.
use super::geometry::{PointF, RectF};
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupAnchor {
    Center = 0,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    BottomLeft,
    TopRight,
    BottomRight,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupPlacement {
    pub anchor_rect: RectF,
    pub anchor: PopupAnchor,
    pub gravity: PopupAnchor,
    pub offset: PointF,
    pub flip_x: bool,
    pub flip_y: bool,
    pub slide: bool,
    pub resize: bool,
}
impl Default for PopupPlacement {
    fn default() -> Self {
        Self {
            anchor_rect: RectF::default(),
            anchor: PopupAnchor::BottomLeft,
            gravity: PopupAnchor::BottomRight,
            offset: PointF::default(),
            flip_x: true,
            flip_y: true,
            slide: true,
            resize: false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacementAnchor {
    pub rect: RectF,
    pub anchor: PopupAnchor,
    pub gravity: PopupAnchor,
}
impl Default for PlacementAnchor {
    fn default() -> Self {
        Self {
            rect: RectF::default(),
            anchor: PopupAnchor::Bottom,
            gravity: PopupAnchor::Bottom,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct WindowStates {
    pub activated: bool,
    pub maximized: bool,
    pub full_screen: bool,
    pub tiled: bool,
}
