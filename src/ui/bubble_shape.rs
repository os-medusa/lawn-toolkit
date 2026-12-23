// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! ui/bubble_shape.cpp: one outline for the popup’s body and its filleted arrow.
use super::{
    geometry::RectF,
    path::{Path, p},
    rounded_path::{corner, extent},
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    None,
    Top,
    Bottom,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleShape {
    pub width: f64,
    pub height: f64,
    pub radius: f64,
    pub continuous_corners: bool,
    pub arrow_edge: Edge,
    pub arrow_position: f64,
    pub arrow_width: f64,
    pub arrow_length: f64,
    pub arrow_tip_radius: f64,
    pub arrow_base_radius: f64,
}
impl Default for BubbleShape {
    fn default() -> Self {
        Self {
            width: 0.,
            height: 0.,
            radius: 0.,
            continuous_corners: true,
            arrow_edge: Edge::None,
            arrow_position: 0.,
            arrow_width: 12.,
            arrow_length: 6.,
            arrow_tip_radius: 1.8,
            arrow_base_radius: 4.,
        }
    }
}
#[derive(Default)]
struct Arrow {
    tip_radius: f64,
    tip_centre: f64,
    base_radius: f64,
    footprint: f64,
}
fn rect(x: f64, y: f64, width: f64, height: f64) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}
impl BubbleShape {
    fn arrow(&self) -> Arrow {
        let hw = self.arrow_width / 2.;
        let h = self.arrow_length;
        if hw <= 0. || h <= 0. {
            return Arrow::default();
        }
        let slant = hw.hypot(h);
        let tip_radius = self.arrow_tip_radius.clamp(0., h * hw / slant);
        let tip_centre = h - tip_radius * slant / hw;
        let tip_start = (hw * hw + tip_centre * h) / slant;
        let base_radius = self
            .arrow_base_radius
            .clamp(0., tip_start * h / (slant - hw));
        let footprint = hw + base_radius * (slant - hw) / h;
        Arrow {
            tip_radius,
            tip_centre,
            base_radius,
            footprint,
        }
    }
    pub fn body_rect(&self) -> RectF {
        let l = self.arrow_length.max(0.);
        let w = self.width;
        let h = self.height;
        match self.arrow_edge {
            Edge::Top => rect(0., l, w, h - l),
            Edge::Bottom => rect(0., 0., w, h - l),
            Edge::Left => rect(l, 0., w - l, h),
            Edge::Right => rect(0., 0., w - l, h),
            Edge::None => rect(0., 0., w, h),
        }
    }
    pub fn minimum_edge_length(&self) -> f64 {
        2. * (self.radius.max(0.) * if self.continuous_corners { 1.5 } else { 1. }
            + self.arrow().footprint
            + 2.)
    }
    pub fn arrow_visible(&self) -> bool {
        let b = self.body_rect();
        if self.arrow_edge == Edge::None
            || self.arrow_width <= 0.
            || self.arrow_length <= 0.
            || b.width <= 0.
            || b.height <= 0.
        {
            return false;
        }
        let edge = if matches!(self.arrow_edge, Edge::Top | Edge::Bottom) {
            b.width
        } else {
            b.height
        };
        let corner = if self.continuous_corners {
            extent(self.radius, edge / 2.)
        } else {
            self.radius.clamp(0., b.width.min(b.height) / 2.)
        };
        edge >= 2. * (corner + self.arrow().footprint + 2.)
    }
    pub fn path(&self) -> Path {
        let body = self.body_rect();
        let mut path = Path::new();
        if body.width <= 0. || body.height <= 0. {
            return path;
        }
        let hor = !matches!(self.arrow_edge, Edge::Left | Edge::Right);
        let (w, b) = if hor {
            (body.width, body.height)
        } else {
            (body.height, body.width)
        };
        let r = self.radius.clamp(0., w.min(b) / 2.);
        let (rx, ry) = if self.continuous_corners {
            (extent(self.radius, w / 2.), extent(self.radius, b / 2.))
        } else {
            (r, r)
        };
        path.move_to(p(rx, 0.));
        if self.continuous_corners {
            corner(&mut path, p(w - rx, ry), rx, ry, 0.);
            corner(&mut path, p(w - rx, b - ry), rx, ry, 90.);
        } else {
            path.arc_to(rect(w - 2. * r, 0., 2. * r, 2. * r), 90., -90.);
            path.arc_to(rect(w - 2. * r, b - 2. * r, 2. * r, 2. * r), 0., -90.);
        }
        if self.arrow_visible() {
            let a = self.arrow();
            let reach = a.footprint;
            let reserve = rx + reach + 2.;
            let c = self.arrow_position.clamp(reserve, w - reserve);
            let side = (self.arrow_width / 2.)
                .atan2(self.arrow_length)
                .to_degrees();
            let circle = |x, y, r| rect(x - r, y - r, 2. * r, 2. * r);
            path.arc_to(
                circle(c + reach, b + a.base_radius, a.base_radius),
                90.,
                90. - side,
            );
            if a.tip_radius > 0. {
                path.arc_to(
                    circle(c, b + a.tip_centre, a.tip_radius),
                    -side,
                    2. * side - 180.,
                );
            } else {
                path.line_to(p(c, b + self.arrow_length));
            }
            path.arc_to(
                circle(c - reach, b + a.base_radius, a.base_radius),
                side,
                90. - side,
            );
        }
        if self.continuous_corners {
            corner(&mut path, p(rx, b - ry), rx, ry, 180.);
            corner(&mut path, p(rx, ry), rx, ry, 270.);
        } else {
            path.arc_to(rect(0., b - 2. * r, 2. * r, 2. * r), 270., -90.);
            path.arc_to(rect(0., 0., 2. * r, 2. * r), 180., -90.);
        }
        path.close();
        match self.arrow_edge {
            Edge::Top => path.transformed([1., 0., 0., -1., 0., self.height]),
            Edge::Left => path.transformed([0., 1., -1., 0., self.width, 0.]),
            Edge::Right => path.transformed([0., 1., 1., 0., 0., 0.]),
            _ => path,
        }
    }
}
