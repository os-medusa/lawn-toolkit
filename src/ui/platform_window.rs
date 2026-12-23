// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Only real platform operations exposed by GPUI Fast. There is no second backend.
pub use super::popup_placement::{
    PopupAnchor, PopupAnchor as PopupGravity, PopupPlacement, WindowStates,
};
use gpui::{AnyWindowHandle, Bounds, Decorations, Window, WindowKind, point, px, size};
impl PopupPlacement {
    pub fn native(self, parent: AnyWindowHandle, grab: bool) -> WindowKind {
        use gpui::popup::{PopupConstraintAdjustment as C, PopupOptions};
        let mut c = C::empty();
        c.set(C::FLIP_X, self.flip_x);
        c.set(C::FLIP_Y, self.flip_y);
        c.set(C::SLIDE_X | C::SLIDE_Y, self.slide);
        c.set(C::RESIZE_X | C::RESIZE_Y, self.resize);
        let r = self.anchor_rect;
        WindowKind::AnchoredPopup(PopupOptions {
            parent,
            anchor_rect: Bounds::new(
                point(px(r.x as f32), px(r.y as f32)),
                size(px(r.width as f32), px(r.height as f32)),
            ),
            anchor: self.anchor.into(),
            gravity: self.gravity.into(),
            offset: point(px(self.offset.x as f32), px(self.offset.y as f32)),
            constraint_adjustment: c,
            grab,
        })
    }
}
impl WindowStates {
    pub fn read(w: &Window) -> Self {
        Self {
            activated: w.is_window_active(),
            maximized: w.is_maximized(),
            full_screen: w.is_fullscreen(),
            tiled: matches!(w.window_decorations(),Decorations::Client{tiling} if tiling.is_tiled()),
        }
    }
}

macro_rules! native_edges {
    ($native:ty) => {
        impl From<PopupAnchor> for $native {
            fn from(e: PopupAnchor) -> Self {
                match e {
                    PopupAnchor::Center => Self::Center,
                    PopupAnchor::Top => Self::Top,
                    PopupAnchor::Bottom => Self::Bottom,
                    PopupAnchor::Left => Self::Left,
                    PopupAnchor::Right => Self::Right,
                    PopupAnchor::TopLeft => Self::TopLeft,
                    PopupAnchor::BottomLeft => Self::BottomLeft,
                    PopupAnchor::TopRight => Self::TopRight,
                    PopupAnchor::BottomRight => Self::BottomRight,
                }
            }
        }
    };
}
native_edges!(gpui::popup::PopupAnchor);
native_edges!(gpui::popup::PopupGravity);
