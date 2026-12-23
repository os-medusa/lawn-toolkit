// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Bounds, TestApp, Window, WindowBounds, WindowOptions, point, prelude::*, px, size};
use lawn_toolkit::ui::{
    geometry::{PointF, SizeF},
    image::Image,
    image_info::ImageInfo,
    zoomable_image_view::ZoomableImageView,
};
struct Host(ZoomableImageView);
impl Render for Host {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.element("viewport", w, cx)
    }
}
#[test]
fn fit_and_anchor_survive_layout_and_rotation() {
    let path = std::env::temp_dir().join(format!("lawn-zoom-{}.png", std::process::id()));
    assert!(Image::new(400, 200).save_png(&path));
    let mut app = TestApp::new();
    app.update(lawn_toolkit::ui::init);
    let mut w = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(100.), px(100.)),
            ))),
            ..Default::default()
        },
        |_, _| {
            let v = ZoomableImageView::new();
            v.set_image(
                &path,
                ImageInfo {
                    readable: true,
                    width: 400,
                    height: 200,
                    ..Default::default()
                },
                SizeF::default(),
                1.,
            );
            Host(v)
        },
    );
    w.draw();
    app.run_until_parked();
    w.draw();
    assert_eq!(w.read(|h, _| h.0.zoom()), 0.25);
    let a = PointF { x: 25., y: 50. };
    let old = w.read(|h, _| h.0.image_point(a));
    w.update(|h, _, cx| {
        h.0.zoom_to(1., a, false);
        cx.notify();
    });
    w.draw();
    assert_eq!(w.read(|h, _| h.0.image_point(a)), old);
    w.update(|h, _, cx| {
        h.0.set_quarter_turns(1);
        cx.notify();
    });
    w.draw();
    assert_eq!(w.read(|h, _| h.0.quarter_turns()), 1);
    assert_eq!(w.read(|h, _| h.0.zoom()), 0.25);
    let over = point(px(50.), px(50.));
    w.simulate_event(gpui::PinchEvent {
        position: over,
        phase: gpui::TouchPhase::Started,
        ..Default::default()
    });
    w.simulate_event(gpui::PinchEvent {
        position: over,
        delta: 2.,
        phase: gpui::TouchPhase::Moved,
        ..Default::default()
    });
    w.simulate_event(gpui::PinchEvent {
        position: over,
        phase: gpui::TouchPhase::Ended,
        ..Default::default()
    });
    w.draw();
    assert_eq!(w.read(|h, _| h.0.zoom()), 0.75);
    w.simulate_event(gpui::ScrollEvent {
        position: over,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(10.))),
        modifiers: gpui::Modifiers {
            control: true,
            ..Default::default()
        },
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    w.draw();
    assert!((w.read(|h, _| h.0.zoom()) - 0.75 * 1.006f64.powi(10)).abs() < 0.00001);
    std::fs::remove_file(path).unwrap();
}
