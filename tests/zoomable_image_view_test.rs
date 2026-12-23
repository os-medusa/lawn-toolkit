// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    geometry::{PointF, SizeF},
    image_info::ImageInfo,
    zoomable_image_view::ZoomGeometry,
};
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn s(width: f64, height: f64) -> SizeF {
    SizeF { width, height }
}
fn model(w: u32, h: u32, ratio: f64) -> ZoomGeometry {
    let mut g = ZoomGeometry::default();
    g.set_viewport(s(100., 100.));
    g.set_image(
        ImageInfo {
            readable: true,
            width: w,
            height: h,
            ..Default::default()
        },
        ratio,
    );
    g
}
#[test]
fn fits_without_upscale_and_restores_pan() {
    let mut g = model(400, 200, 1.);
    assert_eq!(g.zoom(), 0.25);
    assert_eq!(g.frame().y, 25.);
    let anchor = p(25., 50.);
    let before = g.image_point(anchor);
    g.zoom_to(1., anchor);
    assert_eq!(g.image_point(anchor), before);
    g.set_zoom_and_position(2., p(25., 30.));
    assert_eq!(g.pan(), p(25., 30.));
    g.zoom_to(0.01, anchor);
    assert_eq!(g.zoom(), 0.25);
    assert_eq!(g.pan(), p(0., 0.));
    let mut g = model(20, 10, 1.);
    assert_eq!(g.zoom(), 1.);
    g.zoom_to(28., g.center());
    assert_eq!(g.zoom(), 8.);
}
#[test]
fn floating_header_and_quarters_fit_and_pan_like_upstream() {
    let mut g = model(100, 200, 1.);
    g.set_top_inset(20.);
    assert_eq!(g.zoom(), 0.4);
    assert_eq!(g.center(), p(50., 60.));
    assert_eq!(g.image_point(p(50., 20.)).y, 0.);
    g.zoom_to(1., g.center());
    g.set_pan(p(0., 1000.));
    assert_eq!(g.pan().y, 120.);
    assert_eq!(g.image_point(p(50., 99.5)).y, 199.5);
    g.set_quarter_turns(-1);
    assert_eq!(g.quarter_turns(), 3);
    assert_eq!(g.natural_size(), s(200., 100.));
    assert_eq!(g.zoom(), 0.5);
}
#[test]
fn sizes_are_logical_but_zoom_uses_device_pixels() {
    let mut g = model(400, 400, 2.);
    assert_eq!(g.zoom(), 0.5);
    g.set_viewport(s(200., 200.));
    assert_eq!(g.zoom(), 1.);
    let anchor = p(50., 80.);
    assert_eq!(g.image_point(anchor), p(100., 160.));
    g.zoom_by(2., anchor);
    assert_eq!(g.image_point(anchor), p(100., 160.));
}
