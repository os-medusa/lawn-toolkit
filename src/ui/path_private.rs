// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Double-precision adapters for the verb path in ui/path_private.h. GPUI's
//! paint-ready outline is opaque; keep the editable Bezier data for a round trip.
#[cfg(feature = "gpui-fast")]
use super::geometry::PointF;
#[cfg(any(test, feature = "gpui-fast"))]
use super::geometry::RectF;
use super::path::{FillRule, Path};
use kurbo::BezPath;
#[cfg(any(test, feature = "gpui-fast"))]
use kurbo::{Affine, PathEl, Point};
#[cfg(any(test, feature = "gpui-fast"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rounded {
    pub rect: RectF,
    pub radii: [[f64; 2]; 4],
    pub clockwise: bool,
    pub start: usize,
}
#[cfg(any(test, feature = "gpui-fast"))]
#[derive(Clone, Copy)]
struct Segment {
    from: Point,
    to: Point,
    controls: Option<[Point; 2]>,
}
#[cfg(any(test, feature = "gpui-fast"))]
pub(crate) fn rounded_rect(path: &Path, transform: Affine) -> Option<Rounded> {
    let verbs = path.verbs();
    if !(6..=12).contains(&verbs.len()) || !matches!(verbs.last(), Some(PathEl::ClosePath)) {
        return None;
    }
    let PathEl::MoveTo(first) = verbs[0] else {
        return None;
    };
    let first = transform * first;
    let mut current = first;
    let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
    let mut segments = Vec::with_capacity(11);
    let mut cubics = 0;
    for v in &verbs[1..verbs.len() - 1] {
        let (to, controls) = match v {
            PathEl::LineTo(p) => (transform * *p, None),
            PathEl::CurveTo(a, b, p) => {
                cubics += 1;
                (transform * *p, Some([transform * *a, transform * *b]))
            }
            _ => return None,
        };
        segments.push(Segment {
            from: current,
            to,
            controls,
        });
        current = to;
        left = left.min(to.x);
        right = right.max(to.x);
        top = top.min(to.y);
        bottom = bottom.max(to.y);
    }
    if cubics == 0 || cubics > 4 {
        return None;
    }
    segments.push(Segment {
        from: current,
        to: first,
        controls: None,
    });
    let (width, height) = (right - left, bottom - top);
    if !(width > 0. && height > 0. && width.is_finite() && height.is_finite()) {
        return None;
    }
    let eps = width.max(height) * 1e-5 + 1e-6;
    let near = |a: f64, b: f64| (a - b).abs() <= eps;
    let mut radii = [[0.; 2]; 4];
    let mut corner_seen = [false; 4];
    let (mut area, mut travelled) = (0., 0.);
    for s in segments {
        let delta = s.to - s.from;
        let (dx, dy) = (delta.x, delta.y);
        area += s.from.x * s.to.y - s.to.x * s.from.y;
        travelled += dx.abs() + dy.abs();
        let Some([a, b]) = s.controls else {
            let row = near(dy, 0.) && (near(s.from.y, top) || near(s.from.y, bottom));
            let col = near(dx, 0.) && (near(s.from.x, left) || near(s.from.x, right));
            if !row && !col {
                return None;
            }
            continue;
        };
        if near(dx, 0.) || near(dy, 0.) {
            return None;
        }
        let c = if (a.y - s.from.y).abs() <= (a.x - s.from.x).abs() {
            Point::new(s.to.x, s.from.y)
        } else {
            Point::new(s.from.x, s.to.y)
        };
        let l = near(c.x, left);
        let t = near(c.y, top);
        if (!l && !near(c.x, right)) || (!t && !near(c.y, bottom)) {
            return None;
        }
        let i = match (t, l) {
            (true, true) => 0,
            (true, false) => 1,
            (false, false) => 2,
            (false, true) => 3,
        };
        if corner_seen[i] {
            return None;
        }
        corner_seen[i] = true;
        radii[i] = [dx.abs(), dy.abs()];
        let slack = (dx.abs() + dy.abs()) * 0.005 + eps;
        let c1 = s.from.lerp(c, 0.5522847498);
        let c2 = s.to.lerp(c, 0.5522847498);
        if (a.x - c1.x).abs() > slack
            || (a.y - c1.y).abs() > slack
            || (b.x - c2.x).abs() > slack
            || (b.y - c2.y).abs() > slack
        {
            return None;
        }
    }
    if (travelled - 2. * (width + height)).abs() > 8. * eps
        || radii[0][0] + radii[1][0] > width + eps
        || radii[3][0] + radii[2][0] > width + eps
        || radii[0][1] + radii[3][1] > height + eps
        || radii[1][1] + radii[2][1] > height + eps
    {
        return None;
    }
    let joints = [
        (left + radii[0][0], top),
        (right - radii[1][0], top),
        (right, top + radii[1][1]),
        (right, bottom - radii[2][1]),
        (right - radii[2][0], bottom),
        (left + radii[3][0], bottom),
        (left, bottom - radii[3][1]),
        (left, top + radii[0][1]),
    ];
    let mut start = 0;
    let mut nearest = f64::MAX;
    for (i, (x, y)) in joints.into_iter().enumerate() {
        let d = (x - first.x).abs() + (y - first.y).abs();
        if d < nearest {
            nearest = d;
            start = i
        }
    }
    if nearest > 2. * eps {
        return None;
    }
    Some(Rounded {
        rect: RectF {
            x: left,
            y: top,
            width,
            height,
        },
        radii,
        clockwise: area >= 0.,
        start,
    })
}
impl Path {
    /// Original, editable verbs before GPUI closes or decomposes any contour.
    pub fn to_bez_path(&self) -> BezPath {
        self.normalized(false)
    }
    pub fn from_bez_path(geometry: BezPath, fill_rule: FillRule) -> Self {
        Self::from_native_verbs(geometry.into_elements(), fill_rule)
    }
    /// ui/path_private.h scale/offset order: cancel the logical origin in f64,
    /// then scale and only finally narrow each control point to a GPUI pixel.
    #[cfg(feature = "gpui-fast")]
    pub fn gpui_fill_scaled(&self, scale: f64, offset: PointF) -> gpui::Result<gpui::Path> {
        self.gpui_mapped_fill(|p| Point::new((offset.x + p.x) * scale, (offset.y + p.y) * scale))
    }
    #[cfg(feature = "gpui-fast")]
    pub fn gpui_fill_transformed(&self, transform: Affine) -> gpui::Result<gpui::Path> {
        self.gpui_mapped_fill(|p| transform * p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::geometry::PointF;
    fn rect() -> RectF {
        RectF {
            x: 20.,
            y: 10.,
            width: 40.,
            height: 80.,
        }
    }
    #[test]
    fn cutefish_canonical_curve_has_original_direction_start_and_radii() {
        let mut p = Path::new();
        p.add_rounded_rect(rect(), 7., 4.);
        let r = rounded_rect(&p, Affine::IDENTITY).unwrap();
        assert_eq!(r.rect, rect());
        assert_eq!(r.radii, [[7., 4.]; 4]);
        assert!(r.clockwise);
        assert_eq!(r.start, 2);
        let r = rounded_rect(&p, Affine::scale_non_uniform(-2., 3.)).unwrap();
        assert!(!r.clockwise);
        assert_eq!(r.radii, [[14., 12.]; 4]);
        assert_eq!(
            r.rect,
            RectF {
                x: -120.,
                y: 30.,
                width: 80.,
                height: 240.
            }
        );
    }
    #[test]
    fn an_open_or_noncanonical_contour_never_becomes_a_rounded_quad() {
        let mut p = Path::new();
        p.add_rounded_rect(rect(), 5., 5.);
        let mut b = p.to_bez_path().into_elements();
        b.pop();
        assert!(
            rounded_rect(
                &Path::from_bez_path(BezPath::from_vec(b.clone()), p.fill_rule),
                Affine::IDENTITY
            )
            .is_none()
        );
        b.push(PathEl::ClosePath);
        if let PathEl::CurveTo(ref mut c, _, _) = b[2] {
            c.x += 2.;
        } else {
            panic!()
        }
        let p = Path::from_bez_path(BezPath::from_vec(b), p.fill_rule);
        assert!(rounded_rect(&p, Affine::IDENTITY).is_none());
    }
    #[test]
    fn editable_curve_roundtrip_preserves_cubic_quadratic_and_fill_rule() {
        let mut p = Path::new();
        p.move_to(PointF { x: 1., y: 2. });
        p.quad_to(PointF { x: 3., y: 4. }, PointF { x: 5., y: 6. });
        p.cubic_to(
            PointF { x: 6., y: 5. },
            PointF { x: 3., y: 2. },
            PointF { x: 10., y: 7. },
        );
        p.close();
        p.fill_rule = FillRule::EvenOdd;
        let b = p.to_bez_path();
        assert_eq!(p, Path::from_bez_path(b, p.fill_rule));
    }
}
