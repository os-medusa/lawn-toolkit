// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The stock two-stop, axis-aligned gradient used by the native rounded quad.
use super::{
    geometry::{PointF, RectF},
    painter::{Corners, Painter, Unsupported},
    path::LinearGradient,
};
impl Painter<'_> {
    /// GPUI defines stop offsets on the shape's box. Keep the source gradient
    /// anchored to the *logical* coordinates, even when the shape itself snaps.
    pub fn fill_rounded_rect_gradient(
        &mut self,
        rect: RectF,
        radius: f64,
        gradient: &LinearGradient,
        corners: Corners,
    ) -> gpui::Result<()> {
        if gradient.stops.is_empty() || rect.width <= 0. || rect.height <= 0. {
            return Ok(());
        }
        if gradient.stops.len() == 1 {
            return self.fill_rounded_rect(rect, radius, gradient.stops[0].color, corners);
        }
        let [a, b, c, d, _, _] = self.transform().as_coeffs();
        if [a, b, c, d] != [1., 0., 0., 1.]
            || corners != Corners::Circular
            || gradient.stops.len() != 2
        {
            return Err(Unsupported("general affine, continuous or multistop gradient").into());
        }
        let o = self.offset();
        let box_ = self.logical_device_rect(self.snapped_rect(rect));
        let start = gradient.start + o;
        let end = gradient.end + o;
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let (angle, fraction): (f32, Box<dyn Fn(PointF) -> f64>) = if dx.abs() < 1e-10 && dy != 0. {
            if dy > 0. {
                (180., Box::new(move |p| (p.y - box_.y) / box_.height))
            } else {
                (0., Box::new(move |p| (box_.bottom() - p.y) / box_.height))
            }
        } else if dy.abs() < 1e-10 && dx != 0. {
            if dx > 0. {
                (90., Box::new(move |p| (p.x - box_.x) / box_.width))
            } else {
                (270., Box::new(move |p| (box_.right() - p.x) / box_.width))
            }
        } else {
            return Err(Unsupported("non-axis-aligned Painter gradient").into());
        };
        let stop = |i: usize| {
            let s = gradient.stops[i];
            gpui::linear_color_stop(
                self.ink(s.color),
                fraction(start + (end - start) * s.position) as f32,
            )
        };
        let background = gpui::linear_gradient(angle, stop(0), stop(1));
        self.masked(|w| {
            w.paint_quad(
                gpui::fill(gpui::Bounds::<gpui::Pixels>::from(box_), background)
                    .corner_radii(gpui::px(radius.max(0.) as f32)),
            )
        });
        Ok(())
    }
    /// GPUI's stock monochrome SVG primitive; no replacement SVG rasterizer.
    pub fn draw_svg_tinted(
        &mut self,
        key: impl Into<gpui::SharedString>,
        bytes: Option<&[u8]>,
        rect: RectF,
        tint: super::geometry::Color,
        cx: &gpui::App,
    ) -> gpui::Result<()> {
        let [a, b, c, d, _, _] = self.transform().as_coeffs();
        if [a, b, c, d] != [1., 0., 0., 1.] {
            return Err(Unsupported("rotated SVG").into());
        }
        let r = self.logical_device_rect(self.snapped_rect(rect));
        let color = self.ink(tint).into();
        self.masked(|w| w.paint_svg(r.into(), key.into(), bytes, Default::default(), color, cx))
    }
}
