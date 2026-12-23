// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{TestApp, Window, prelude::*};
use lawn_toolkit::ui::{
    geometry::SizeF,
    image::Image,
    image_view::{FillMode, ImageView, Status},
};
struct Host {
    view: ImageView,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.view.element("picture")
    }
}
#[test]
fn pixels_have_dpr_ready_status_and_native_draw_survives_rotation_and_clearing() {
    let mut app = TestApp::new();
    let mut window = app.open_window(|_, _| {
        let view = ImageView::default();
        view.set_pixels(
            2,
            2,
            &[0x80ff0000, 0xff0000ff, 0, 0xff00ff00, 0xffffffff],
            12,
            false,
            2.,
        );
        Host { view }
    });
    window.draw();
    assert_eq!(window.read(|h, _| h.view.status()), Status::Ready);
    assert_eq!(
        window.read(|h, _| h.view.size_hint()),
        SizeF {
            width: 1.,
            height: 1.
        }
    );
    window.update(|h, _, cx| {
        h.view.set_fill_mode(FillMode::PreserveAspectCrop);
        h.view.set_quarter_turns(-1);
        h.view.set_corner_radius(6.);
        cx.notify();
    });
    window.draw();
    window.update(|h, _, cx| {
        h.view.set_image(&Image::default(), 1.);
        cx.notify();
    });
    window.draw();
    assert_eq!(window.read(|h, _| h.view.status()), Status::Null);
}
#[test]
fn a_gpui_asset_transitions_from_loading_to_ready_then_error() {
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };
    static ID: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "lawn-gpui-load-{}-{}.png",
        std::process::id(),
        ID.fetch_add(1, Ordering::Relaxed)
    ));
    assert!(Image::new(5, 7).save_png(&path));
    let mut app = TestApp::new();
    let mut w = app.open_window(|_, _| Host {
        view: ImageView::new(&path),
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    assert_eq!(w.read(|v, _| v.view.status()), Status::Ready);
    assert_eq!(
        w.read(|v, _| v.view.size_hint()),
        SizeF {
            width: 5.,
            height: 7.
        }
    );
    fs::write(&path, b"broken").unwrap();
    w.update(|h, _, cx| {
        h.view.set_source(&path);
        cx.notify();
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    assert_eq!(w.read(|v, _| v.view.status()), Status::Error);
    fs::remove_file(path).unwrap();
}
