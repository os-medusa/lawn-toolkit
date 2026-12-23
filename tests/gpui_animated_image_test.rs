// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{TestApp, Window, prelude::*};
use lawn_toolkit::ui::animated_image::AnimatedImage;
use std::time::Duration;
struct Host(AnimatedImage);
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.element()
    }
}
#[test]
fn frames_load_via_native_asset_and_follow_the_window_clock() {
    let path = std::env::temp_dir().join(format!("lawn-animated-{}.gif", std::process::id()));
    {
        let mut file = std::fs::File::create(&path).unwrap();
        let mut enc = image::codecs::gif::GifEncoder::new(&mut file);
        enc.set_repeat(image::codecs::gif::Repeat::Infinite)
            .unwrap();
        for p in [[255, 0, 0, 255], [0, 255, 0, 255]] {
            enc.encode_frame(image::Frame::from_parts(
                image::RgbaImage::from_pixel(2, 2, image::Rgba(p)),
                0,
                0,
                image::Delay::from_numer_denom_ms(50, 1),
            ))
            .unwrap();
        }
    }
    let mut app = TestApp::new();
    let mut w = app.open_window(|_, _| {
        let v = AnimatedImage::default();
        v.load(&path);
        Host(v)
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    assert!(w.read(|h, _| h.0.is_loaded()));
    assert_eq!(w.read(|h, _| h.0.frame_count()), 2);
    assert_eq!(w.read(|h, _| h.0.loop_count()), -1);
    assert_eq!(w.read(|h, _| h.0.current_frame()), 0);
    app.advance_clock(Duration::from_millis(55));
    // The headless platform does not dispatch the native display-link's
    // on_next_frame callbacks when TestAppWindow::draw() is called directly.
    // Invalidate for that display tick before rendering at the virtual time.
    w.update(|_, window, cx| {
        window.refresh();
        cx.notify();
    });
    w.draw();
    assert_eq!(w.read(|h, _| h.0.current_frame()), 1);
    w.update(|h, _, cx| {
        h.0.set_playing(false);
        cx.notify();
    });
    app.advance_clock(Duration::from_millis(70));
    w.draw();
    assert_eq!(w.read(|h, _| h.0.current_frame()), 1);
    w.update(|h, _, cx| {
        h.0.jump_to_frame(0);
        cx.notify();
    });
    w.draw();
    assert_eq!(w.read(|h, _| h.0.current_frame()), 0);
    std::fs::remove_file(path).unwrap();
}
