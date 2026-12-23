// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Application paths from ui/path.cpp. GPUI builds and paints the curves;
//! kurbo supplies the geometry queries that were delegated to Skia.
use super::geometry::{Color, PointF, RectF};
use kurbo::{Affine, BezPath, PathEl, Point, Shape};
pub use kurbo::{Cap as LineCap, Join as LineJoin};
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum FillRule {
    #[default]
    Winding,
    EvenOdd,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ElementType {
    MoveTo,
    LineTo,
    CurveTo,
    CurveToData,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Element {
    pub kind: ElementType,
    pub point: PointF,
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Path {
    verbs: Vec<PathEl>,
    pub fill_rule: FillRule,
}
pub(crate) fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn k(p: PointF) -> Point {
    Point::new(p.x, p.y)
}
fn f(pt: Point) -> PointF {
    p(pt.x, pt.y)
}
impl Path {
    pub(crate) fn verbs(&self) -> &[kurbo::PathEl] {
        &self.verbs
    }
    pub(super) fn from_native_verbs(verbs: Vec<PathEl>, fill_rule: FillRule) -> Self {
        Self { verbs, fill_rule }
    }
    pub fn new() -> Self {
        Self::default()
    }
    pub fn move_to(&mut self, p: PointF) {
        self.verbs.push(PathEl::MoveTo(k(p)));
    }
    pub fn line_to(&mut self, p: PointF) {
        self.verbs.push(PathEl::LineTo(k(p)));
    }
    pub fn quad_to(&mut self, c: PointF, p: PointF) {
        self.verbs.push(PathEl::QuadTo(k(c), k(p)));
    }
    pub fn cubic_to(&mut self, a: PointF, b: PointF, p: PointF) {
        self.verbs.push(PathEl::CurveTo(k(a), k(b), k(p)));
    }
    pub fn close(&mut self) {
        self.verbs.push(PathEl::ClosePath);
    }
    pub fn arc_to(&mut self, r: RectF, start: f64, sweep: f64) {
        if r.width <= 0. || r.height <= 0. {
            return;
        }
        // Keep malformed input out of a potentially unbounded angle subdivision.
        if !start.is_finite() || !sweep.is_finite() {
            return;
        }
        let rx = r.width / 2.;
        let ry = r.height / 2.;
        let at = |a: f64| p(r.x + rx + rx * a.cos(), r.y + ry - ry * a.sin());
        let start = start.to_radians();
        let first = at(start);
        match self.verbs.last() {
            None | Some(PathEl::ClosePath) => self.move_to(first),
            Some(v) if v.end_point() != Some(k(first)) => self.line_to(first),
            _ => {}
        }
        let count = ((sweep.abs() / 90. - 1e-9).ceil() as i32).max(1);
        let step = sweep.to_radians() / f64::from(count);
        let d = 4. / 3. * (step / 4.).tan();
        for i in 0..count {
            let a = start + step * f64::from(i);
            let b = a + step;
            let begin = at(a);
            let end = at(b);
            self.cubic_to(
                p(begin.x - d * rx * a.sin(), begin.y - d * ry * a.cos()),
                p(end.x + d * rx * b.sin(), end.y + d * ry * b.cos()),
                end,
            );
        }
    }
    pub fn clear(&mut self) {
        self.verbs.clear();
    }
    pub fn is_empty(&self) -> bool {
        self.verbs.is_empty() || matches!(self.verbs.as_slice(), [PathEl::MoveTo(_)])
    }
    pub fn add_rect(&mut self, r: RectF) {
        let a = r.top_left();
        self.move_to(a);
        self.line_to(p(r.right(), r.y));
        self.line_to(p(r.right(), r.bottom()));
        self.line_to(p(r.x, r.bottom()));
        self.line_to(a);
        self.close();
    }
    pub fn add_rounded_rect(&mut self, r: RectF, rx: f64, ry: f64) {
        let rx = rx.clamp(0., (r.width / 2.).max(0.));
        let ry = ry.clamp(0., (r.height / 2.).max(0.));
        if rx <= 0. || ry <= 0. {
            self.add_rect(r);
            return;
        }
        let kx = rx * 0.5522847498;
        let ky = ry * 0.5522847498;
        let (l, t, r, b) = (r.x, r.y, r.right(), r.bottom());
        self.move_to(p(r, t + ry));
        self.line_to(p(r, b - ry));
        self.cubic_to(p(r, b - ry + ky), p(r - rx + kx, b), p(r - rx, b));
        self.line_to(p(l + rx, b));
        self.cubic_to(p(l + rx - kx, b), p(l, b - ry + ky), p(l, b - ry));
        self.line_to(p(l, t + ry));
        self.cubic_to(p(l, t + ry - ky), p(l + rx - kx, t), p(l + rx, t));
        self.line_to(p(r - rx, t));
        self.cubic_to(p(r - rx + kx, t), p(r, t + ry - ky), p(r, t + ry));
        self.close();
    }
    pub fn add_ellipse(&mut self, r: RectF) {
        let rx = r.width / 2.;
        let ry = r.height / 2.;
        let x = r.x + rx;
        let y = r.y + ry;
        let kx = rx * 0.5522847498;
        let ky = ry * 0.5522847498;
        self.move_to(p(x + rx, y));
        self.cubic_to(p(x + rx, y + ky), p(x + kx, y + ry), p(x, y + ry));
        self.cubic_to(p(x - kx, y + ry), p(x - rx, y + ky), p(x - rx, y));
        self.cubic_to(p(x - rx, y - ky), p(x - kx, y - ry), p(x, y - ry));
        self.cubic_to(p(x + kx, y - ry), p(x + rx, y - ky), p(x + rx, y));
        self.close();
    }
    pub fn add_polygon(&mut self, points: &[PointF], closed: bool) {
        if let Some((a, tail)) = points.split_first() {
            self.move_to(*a);
            for &p in tail {
                self.line_to(p);
            }
            if closed {
                self.close();
            }
        }
    }
    pub fn add_path(&mut self, other: &Path) {
        self.verbs.extend_from_slice(&other.verbs);
    }
    pub(super) fn normalized(&self, close_open: bool) -> BezPath {
        let mut path = BezPath::new();
        let mut start = Point::ZERO;
        let mut open = false;
        for &v in &self.verbs {
            match v {
                PathEl::MoveTo(a) => {
                    if open && close_open {
                        path.close_path();
                    }
                    start = a;
                    open = true;
                    path.push(v);
                }
                PathEl::ClosePath => {
                    if open {
                        path.close_path();
                    }
                    open = false;
                }
                _ => {
                    if !open {
                        path.move_to(start);
                        open = true;
                    }
                    path.push(v);
                }
            }
        }
        if open && close_open {
            path.close_path();
        }
        path
    }
    pub fn contains(&self, point: PointF) -> bool {
        let n = self.normalized(true).winding(k(point));
        match self.fill_rule {
            FillRule::Winding => n != 0,
            FillRule::EvenOdd => n % 2 != 0,
        }
    }
    pub fn bounding_rect(&self) -> RectF {
        let mut bounds = None;
        let path = self.normalized(false);
        for s in path.segments() {
            let r = s.bounding_box();
            bounds = Some(bounds.map_or(r, |v: kurbo::Rect| v.union(r)));
        }
        for el in path.elements() {
            if let PathEl::MoveTo(p) = el {
                let r = kurbo::Rect::from_points(*p, *p);
                bounds = Some(bounds.map_or(r, |v| v.union(r)));
            }
        }
        bounds.map_or_else(RectF::default, |r| RectF {
            x: r.x0,
            y: r.y0,
            width: r.width(),
            height: r.height(),
        })
    }
    pub fn control_point_rect(&self) -> RectF {
        let mut bounds = None;
        let mut include = |p: Point| {
            let r = kurbo::Rect::from_points(p, p);
            bounds = Some(bounds.map_or(r, |v: kurbo::Rect| v.union(r)));
        };
        for &v in &self.verbs {
            match v {
                PathEl::MoveTo(a) | PathEl::LineTo(a) => include(a),
                PathEl::QuadTo(a, b) => {
                    include(a);
                    include(b);
                }
                PathEl::CurveTo(a, b, c) => {
                    include(a);
                    include(b);
                    include(c);
                }
                PathEl::ClosePath => {}
            }
        }
        bounds.map_or_else(RectF::default, |r| RectF {
            x: r.x0,
            y: r.y0,
            width: r.width(),
            height: r.height(),
        })
    }
    pub fn elements(&self) -> Vec<Element> {
        use ElementType::*;
        let mut list: Vec<Element> = vec![];
        let mut start = Point::ZERO;
        let mut previous = Point::ZERO;
        for &el in self.normalized(false).elements() {
            match el {
                PathEl::MoveTo(a) => {
                    if list.last().is_some_and(|e| e.kind == MoveTo) {
                        list.pop();
                    }
                    list.push(Element {
                        kind: MoveTo,
                        point: f(a),
                    });
                    start = a;
                    previous = a;
                }
                PathEl::LineTo(a) => {
                    list.push(Element {
                        kind: LineTo,
                        point: f(a),
                    });
                    previous = a;
                }
                PathEl::QuadTo(c, end) => {
                    for (kind, pt) in [
                        (CurveTo, previous.lerp(c, 2. / 3.)),
                        (CurveToData, end.lerp(c, 2. / 3.)),
                        (CurveToData, end),
                    ] {
                        list.push(Element { kind, point: f(pt) });
                    }
                    previous = end;
                }
                PathEl::CurveTo(a, b, c) => {
                    for (kind, pt) in [(CurveTo, a), (CurveToData, b), (CurveToData, c)] {
                        list.push(Element { kind, point: f(pt) });
                    }
                    previous = c;
                }
                PathEl::ClosePath => {
                    if previous != start {
                        list.push(Element {
                            kind: LineTo,
                            point: f(start),
                        });
                    }
                    previous = start;
                }
            }
        }
        list
    }
    pub fn element_count(&self) -> usize {
        self.elements().len()
    }
    pub fn transformed(&self, m: [f64; 6]) -> Self {
        let a = Affine::new(m);
        Self {
            verbs: self.verbs.iter().map(|e| a * *e).collect(),
            fill_rule: self.fill_rule,
        }
    }
    pub fn translated(&self, dx: f64, dy: f64) -> Self {
        self.transformed([1., 0., 0., 1., dx, dy])
    }
    pub fn translate(&mut self, dx: f64, dy: f64) {
        *self = self.translated(dx, dy);
    }
    pub fn to_subpath_polygons(&self, tolerance: f64) -> Vec<Vec<PointF>> {
        let mut result = vec![];
        let mut poly = vec![];
        let elements = self.elements();
        let mut i = 0;
        while i < elements.len() {
            let e = elements[i];
            match e.kind {
                ElementType::MoveTo => {
                    if poly.len() > 1 {
                        result.push(std::mem::take(&mut poly));
                    }
                    poly.clear();
                    poly.push(e.point);
                }
                ElementType::LineTo => poly.push(e.point),
                ElementType::CurveTo => {
                    let a = k(*poly.last().unwrap());
                    let b = k(e.point);
                    let c = k(elements[i + 1].point);
                    let d = k(elements[i + 2].point);
                    let length = a.distance(b) + b.distance(c) + c.distance(d);
                    let count =
                        ((length / tolerance.max(1e-3)).sqrt().ceil() as usize).clamp(1, 1000);
                    use kurbo::ParamCurve;
                    let curve = kurbo::CubicBez::new(a, b, c, d);
                    for j in 1..=count {
                        poly.push(f(curve.eval(j as f64 / count as f64)));
                    }
                    i += 2;
                }
                ElementType::CurveToData => {}
            }
            i += 1;
        }
        if poly.len() > 1 {
            result.push(poly);
        }
        result
    }
    pub fn stroked(&self, width: f64, cap: LineCap, join: LineJoin, miter_limit: f64) -> Self {
        let style = kurbo::Stroke::new(width)
            .with_start_cap(cap)
            .with_end_cap(cap)
            .with_join(join)
            .with_miter_limit(miter_limit);
        self.stroke_outline(&style)
    }
    /// Geometry of a stroke, including its dash pattern, before the canvas transform.
    pub fn stroke_outline(&self, style: &kurbo::Stroke) -> Self {
        let path = kurbo::stroke(self.normalized(false), style, &Default::default(), 0.1);
        Self {
            verbs: path.into_elements(),
            fill_rule: FillRule::Winding,
        }
    }
    #[cfg(feature = "gpui-fast")]
    fn gpui_builder(
        &self,
        map: impl Fn(Point) -> Point,
        mut builder: gpui::PathBuilder,
    ) -> gpui::Result<gpui::Path> {
        let pt = |p: Point| {
            let p = map(p);
            gpui::point(gpui::px(p.x as f32), gpui::px(p.y as f32))
        };
        for &e in self.normalized(false).elements() {
            match e {
                PathEl::MoveTo(a) => builder.move_to(pt(a)),
                PathEl::LineTo(a) => builder.line_to(pt(a)),
                PathEl::QuadTo(a, b) => builder.curve_to(pt(b), pt(a)),
                PathEl::CurveTo(a, b, c) => builder.cubic_bezier_to(pt(c), pt(a), pt(b)),
                PathEl::ClosePath => builder.close(),
            }
        }
        builder.build()
    }
    #[cfg(feature = "gpui-fast")]
    pub fn gpui_fill(&self, origin: PointF) -> gpui::Result<gpui::Path> {
        self.gpui_fill_scaled(1., origin)
    }
    #[cfg(feature = "gpui-fast")]
    pub(super) fn gpui_mapped_fill(
        &self,
        map: impl Fn(Point) -> Point,
    ) -> gpui::Result<gpui::Path> {
        let rule = match self.fill_rule {
            FillRule::Winding => gpui::FillRule::NonZero,
            FillRule::EvenOdd => gpui::FillRule::EvenOdd,
        };
        self.gpui_builder(
            map,
            gpui::PathBuilder::fill()
                .with_style(gpui::PathStyle::Fill(gpui::FillOptions { fill_rule: rule })),
        )
    }
    #[cfg(feature = "gpui-fast")]
    pub fn gpui_stroke(
        &self,
        origin: PointF,
        options: gpui::StrokeOptions,
    ) -> gpui::Result<gpui::Path> {
        self.gpui_builder(
            |p| Point::new(origin.x + p.x, origin.y + p.y),
            gpui::PathBuilder::default().with_style(gpui::PathStyle::Stroke(options)),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub position: f64,
    pub color: Color,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    pub start: PointF,
    pub end: PointF,
    pub stops: Vec<GradientStop>,
}
impl LinearGradient {
    pub fn vertical(r: RectF, top: Color, bottom: Color) -> Self {
        Self {
            start: r.top_left(),
            end: p(r.x, r.bottom()),
            stops: vec![
                GradientStop {
                    position: 0.,
                    color: top,
                },
                GradientStop {
                    position: 1.,
                    color: bottom,
                },
            ],
        }
    }
}
