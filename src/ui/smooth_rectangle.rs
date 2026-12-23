// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native GPUI rounded quad adapter for ui/smooth_rectangle.cpp. Deliberately
//! no SkVertices strip, AA ramp shader or software rasterization.
use super::geometry::RectF;
pub fn metrics(rect: RectF, radius: f64, border: f64) -> (f64, f64) {
    let size = rect.width.min(rect.height).max(0.);
    (
        radius.max(0.).min(size * 0.4999),
        border.max(0.).min(size * 0.5),
    )
}
#[cfg(feature = "gpui-fast")]
pub fn draw_smooth_rounded_rectangle(
    window: &mut gpui::Window,
    rect: RectF,
    radius: f64,
    fill: super::geometry::Color,
    border_width: f64,
    border: super::geometry::Color,
    opacity: f32,
) {
    if rect.width <= 0. || rect.height <= 0. {
        return;
    }
    let alpha = |color| {
        let mut c = gpui::Rgba::from(color);
        c.a *= opacity.clamp(0., 1.);
        c
    };
    let (r, pen) = metrics(rect, radius, border_width);
    let px = |n: f64| gpui::px(n as f32);
    let b = gpui::Bounds::new(
        gpui::point(px(rect.x), px(rect.y)),
        gpui::size(px(rect.width), px(rect.height)),
    );
    window.paint_quad(
        gpui::fill(b, alpha(fill))
            .corner_radii(px(r))
            .border_widths(px(pen))
            .border_color(alpha(border)),
    );
}
