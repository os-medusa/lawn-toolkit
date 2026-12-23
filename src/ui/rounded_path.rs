// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The source's eight cubic segments per continuous (x³ + y³ = 1) corner.
use super::{
    geometry::{PointF, RectF},
    path::{Path, p},
};
pub(crate) fn extent(radius: f64, half: f64) -> f64 {
    (radius * 1.5).clamp(0., half.max(0.))
}
pub(crate) fn corner(path: &mut Path, centre: PointF, rx: f64, ry: f64, angle: f64) {
    let (sn, cs) = angle.to_radians().sin_cos();
    let map = |v: PointF| {
        p(
            centre.x + rx * (cs * v.x - sn * v.y),
            centre.y + ry * (sn * v.x + cs * v.y),
        )
    };
    let diagonal = 0.5_f64.cbrt();
    let sample = |t: f64| {
        if t <= 1. {
            let x = diagonal * t;
            let y = (1. - x * x * x).cbrt();
            (p(x, -y), p(diagonal, diagonal * x * x / (y * y)))
        } else {
            let y = diagonal * (2. - t);
            let x = (1. - y * y * y).cbrt();
            (p(x, -y), p(diagonal * y * y / (x * x), diagonal))
        }
    };
    path.line_to(map(sample(0.).0));
    let step = 0.25;
    for i in 0..8 {
        let (start, t1) = sample(i as f64 * step);
        let (end, t2) = sample((i + 1) as f64 * step);
        let mut a = start + t1 * (step / 3.);
        let mut b = end - t2 * (step / 3.);
        if i == 0 {
            b.y = -1.;
        }
        if i == 7 {
            a.x = 1.;
        }
        path.cubic_to(map(a), map(b), map(end));
    }
}
pub fn rounded_rect_path(r: RectF, radius: f64, continuous: bool) -> Path {
    let mut path = Path::new();
    if r.width <= 0. || r.height <= 0. {
        return path;
    }
    if !continuous {
        let radius = radius.clamp(0., r.width.min(r.height) / 2.);
        path.add_rounded_rect(r, radius, radius);
        return path;
    }
    let w = r.width;
    let h = r.height;
    let rx = extent(radius, w / 2.);
    let ry = extent(radius, h / 2.);
    if rx <= 0. || ry <= 0. {
        path.add_rect(r);
        return path;
    }
    path.move_to(p(rx, 0.));
    corner(&mut path, p(w - rx, ry), rx, ry, 0.);
    corner(&mut path, p(w - rx, h - ry), rx, ry, 90.);
    corner(&mut path, p(rx, h - ry), rx, ry, 180.);
    corner(&mut path, p(rx, ry), rx, ry, 270.);
    path.close();
    path.translated(r.x, r.y)
}
