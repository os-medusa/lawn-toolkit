// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Bounds, TestApp, Window, WindowBounds, WindowOptions, point, prelude::*, px, size};
use lawn_toolkit::ui::{
    geometry::SizeF,
    image::Image,
    image_view::{FillMode, ImageView, Status},
    thumbnail_cache::{ThumbnailCache, cache_name, file_uri},
};
struct Host(ImageView);
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.element("thumb")
    }
}
#[test]
fn native_asset_uses_freedesktop_cache_at_requested_device_extent() {
    use std::fs;
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let home = std::env::temp_dir().join(format!("lawn-native-thumb-{n}"));
    fs::create_dir(&home).unwrap();
    let path = home.join("original.png");
    Image::new(300, 150).save_png(&path);
    let root = home.join("cache");
    let mut app = TestApp::new();
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(200.), px(100.)),
        ))),
        ..Default::default()
    };
    let mut w = app.open_window_with_options(opts, |_, _| {
        let v = ImageView::new(&path);
        v.set_fill_mode(FillMode::PreserveAspectCrop);
        v.set_thumbnail_cache(Some(&ThumbnailCache::new(&root)));
        Host(v)
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    assert_eq!(w.read(|h, _| h.0.status()), Status::Ready);
    // The headless screen can be HiDPI. Pick the flavour in device pixels,
    // not from the logical size in WindowOptions.
    let (extent, dir) = w.update(|_, window, _| {
        let size = window.viewport_size();
        let scale = f64::from(window.scale_factor());
        lawn_toolkit::ui::thumbnail_cache::flavor(
            (f64::from(size.width) * scale).round() as u32,
            (f64::from(size.height) * scale).round() as u32,
        )
        .unwrap()
    });
    assert_eq!(
        w.read(|h, _| h.0.size_hint()),
        SizeF {
            width: f64::from(extent),
            height: f64::from(extent) / 2.
        }
    );
    assert!(root.join(dir).join(cache_name(&file_uri(&path))).is_file());
    fs::remove_dir_all(home).unwrap();
}
