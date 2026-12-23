// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Geometry adapter for the Cutefish rounded-shape painter. Stock GPUI
//! curves replace the upstream SkSL/CPU coverage engine.
use super::{
    geometry::{Color, Rect, RectF},
    path::{FillRule, Path},
    rounded_path::rounded_rect_path,
};
pub struct RoundedShapeSpec {
    pub quad: Rect,
    pub radius: f64,
    pub inset: f64,
    pub border_width: f64,
    pub continuous: bool,
    /// Straight RGBA, including opacity (GPUI premultiplies at paint time).
    pub fill: Color,
    pub border: Color,
}
impl RoundedShapeSpec {
    /// Coordinates are device pixels here; convert once for the GPUI window.
    pub fn contours(&self, scale: f64) -> (Path, Path) {
        let s = if scale.is_finite() && scale > 0. {
            scale
        } else {
            1.
        };
        let q = &self.quad;
        if q.width <= 0 || q.height <= 0 {
            return (Path::new(), Path::new());
        }
        let r = RectF {
            x: f64::from(q.x) / s,
            y: f64::from(q.y) / s,
            width: f64::from(q.width) / s,
            height: f64::from(q.height) / s,
        };
        let outer_radius = (self.radius - self.inset).max(0.) / s;
        let outer = rounded_rect_path(r, outer_radius, self.continuous);
        let pen = (self.border_width / s).max(0.);
        if pen == 0. {
            return (outer, Path::new());
        }
        let inner = rounded_rect_path(
            r.adjusted(pen, pen, -pen, -pen),
            (outer_radius - pen).max(0.),
            self.continuous,
        );
        let mut ring = outer;
        ring.fill_rule = FillRule::EvenOdd;
        ring.add_path(&inner);
        (inner, ring)
    }
    #[cfg(feature = "gpui-fast")]
    pub fn paint(&self, w: &mut gpui::Window) -> gpui::Result<()> {
        let (fill, border) = self.contours(w.scale_factor().into());
        for (path, c) in [(fill, self.fill), (border, self.border)] {
            if c.a > 0 && !path.is_empty() {
                w.paint_path(path.gpui_fill(Default::default())?, gpui::Rgba::from(c));
            }
        }
        Ok(())
    }
}
