// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Typed conversions from ui/geometry_conversions.h. Native GPUI bounds are logical
//! pixels, not physical/device rectangles.
use crate::{base::geometry as base, ui::geometry as ui};
macro_rules! pair {
    ($a:ty, $b:ty, $($field:ident),+) => {
        impl From<$a> for $b {
            fn from(v: $a) -> Self { Self::new($(v.$field),+) }
        }
        impl From<$b> for $a {
            fn from(v: $b) -> Self { Self { $($field: v.$field),+ } }
        }
    };
}
pair!(ui::PointF, base::PointF, x, y);
pair!(ui::SizeF, base::SizeF, width, height);
macro_rules! rect {
    ($a:ty, $b:ty) => {
        impl From<$a> for $b {
            fn from(v: $a) -> Self {
                Self::new(v.x, v.y, v.width, v.height)
            }
        }
        impl From<$b> for $a {
            fn from(v: $b) -> Self {
                Self {
                    x: v.x(),
                    y: v.y(),
                    width: v.width(),
                    height: v.height(),
                }
            }
        }
    };
}
rect!(ui::RectF, base::RectF);
rect!(ui::Rect, base::Rect);
pair!(ui::Margins, base::InsetsF, left, top, right, bottom);
#[cfg(feature = "gpui-fast")]
mod gpui_types {
    use super::ui::*;
    use gpui::{Bounds, Pixels, point, px, size};
    impl From<PointF> for gpui::Point<Pixels> {
        fn from(p: PointF) -> Self {
            point(px(p.x as f32), px(p.y as f32))
        }
    }
    impl From<gpui::Point<Pixels>> for PointF {
        fn from(p: gpui::Point<Pixels>) -> Self {
            Self {
                x: p.x.into(),
                y: p.y.into(),
            }
        }
    }
    impl From<SizeF> for gpui::Size<Pixels> {
        fn from(s: SizeF) -> Self {
            size(px(s.width as f32), px(s.height as f32))
        }
    }
    impl From<gpui::Size<Pixels>> for SizeF {
        fn from(s: gpui::Size<Pixels>) -> Self {
            Self {
                width: s.width.into(),
                height: s.height.into(),
            }
        }
    }
    impl From<RectF> for Bounds<Pixels> {
        fn from(r: RectF) -> Self {
            Bounds::new(r.top_left().into(), r.size().into())
        }
    }
    impl From<Bounds<Pixels>> for RectF {
        fn from(b: Bounds<Pixels>) -> Self {
            Self {
                x: b.origin.x.into(),
                y: b.origin.y.into(),
                width: b.size.width.into(),
                height: b.size.height.into(),
            }
        }
    }
}
