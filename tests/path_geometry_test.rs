// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    geometry::{Color, PointF, Rect, RectF},
    path::{ElementType, FillRule, LineCap, LineJoin, Path},
    rounded_path::rounded_rect_path,
    rounded_shape::RoundedShapeSpec,
    smooth_rectangle::metrics,
};
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn r(x: f64, y: f64, width: f64, height: f64) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}
#[test]
fn queries_respect_subpaths_fill_rules_and_open_contours() {
    let mut path = Path::new();
    path.add_rect(r(10., 10., 50., 40.));
    path.add_rect(r(20., 20., 20., 20.));
    assert!(path.contains(p(25., 25.)));
    path.fill_rule = FillRule::EvenOdd;
    assert!(!path.contains(p(25., 25.)));
    assert!(path.contains(p(12., 18.)));
    assert_eq!(path.bounding_rect(), r(10., 10., 50., 40.));
    path.clear();
    assert!(path.is_empty());
    assert_eq!(path.fill_rule, FillRule::EvenOdd);
    path.add_polygon(&[p(1., 1.), p(9., 1.), p(5., 9.)], false);
    assert!(path.contains(p(5., 3.)));
}
#[test]
fn bounds_curves_quadratics_and_polygons() {
    let mut path = Path::new();
    path.move_to(p(50., 50.));
    path.move_to(p(0., 0.));
    path.quad_to(p(10., 20.), p(20., 0.));
    assert_eq!(path.elements().len(), 4);
    assert_eq!(path.elements()[1].kind, ElementType::CurveTo);
    let mut path = Path::new();
    path.move_to(p(0., 0.));
    path.quad_to(p(10., 20.), p(20., 0.));
    assert_eq!(path.control_point_rect(), r(0., 0., 20., 20.));
    assert_eq!(path.bounding_rect(), r(0., 0., 20., 10.));
    let flat = path.to_subpath_polygons(0.25);
    assert_eq!(flat.len(), 1);
    assert!(flat[0].len() > 4);
    assert_eq!(flat[0].last(), Some(&p(20., 0.)));
    let tr = path.translated(2., 3.);
    assert_eq!(tr.bounding_rect(), r(2., 3., 20., 10.));
}
#[test]
fn outlined_strokes_and_rounded_rings() {
    let mut path = Path::new();
    path.move_to(p(2., 10.));
    path.line_to(p(12., 10.));
    let stroke = path.stroked(4., LineCap::Square, LineJoin::Bevel, 2.);
    assert!(stroke.contains(p(1., 10.)));
    assert!(!stroke.contains(p(0., 13.)));
    assert_eq!(stroke.bounding_rect(), r(0., 8., 14., 4.));
    let rr = rounded_rect_path(r(5., 7., 40., 30.), 6., true);
    let box_ = rr.bounding_rect();
    assert!((box_.width - 40.).abs() < 1e-9);
    assert!(rr.contains(p(25., 22.)));
    assert!(!rr.contains(p(5.1, 7.1)));
    let spec = RoundedShapeSpec {
        quad: Rect {
            x: 4,
            y: 8,
            width: 80,
            height: 40,
        },
        radius: 12.,
        inset: 0.,
        border_width: 4.,
        continuous: true,
        fill: Color::rgb(0),
        border: Color::rgb(0xffffff),
    };
    let (inside, rim) = spec.contours(2.);
    assert!(inside.contains(p(22., 14.)));
    assert!(!rim.contains(p(22., 14.)));
    assert!(rim.contains(p(22., 5.)));
    assert_eq!(metrics(r(0., 0., 40., 20.), 200., 60.), (20. * 0.4999, 10.));
}
