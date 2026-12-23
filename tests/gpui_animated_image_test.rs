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

fn load_still_or_animation(path: &std::path::Path) -> (bool, usize, i32) {
    let mut app = TestApp::new();
    let mut w = app.open_window(|_, _| {
        let v = AnimatedImage::default();
        v.load(path);
        Host(v)
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    w.read(|h, _| (h.0.is_loaded(), h.0.frame_count(), h.0.loop_count()))
}
#[test]
fn apng_is_a_still_and_short_still_files_load() {
    let p = std::env::temp_dir().join(format!("lawn-apng-{}.png", std::process::id()));
    let mut enc = png::Encoder::new(std::fs::File::create(&p).unwrap(), 1, 1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_animated(2, 0).unwrap();
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&[255, 0, 0, 255]).unwrap();
    writer.write_image_data(&[0, 255, 0, 255]).unwrap();
    writer.finish().unwrap();
    let info = lawn_toolkit::ui::image_info::read_image_info(&p, "image/apng");
    assert!(info.animated);
    assert_eq!(load_still_or_animation(&p), (true, 1, 0));
    let _ = std::fs::remove_file(p);
    let p = std::env::temp_dir().join(format!("lawn-short-{}.pbm", std::process::id()));
    std::fs::write(&p, b"P1 1 1 0").unwrap();
    assert_eq!(load_still_or_animation(&p), (true, 1, 0));
    let _ = std::fs::remove_file(p);
}
#[test]
fn corrupt_gif_tail_keeps_the_complete_prefix_frames() {
    let p = std::env::temp_dir().join(format!("lawn-gif-prefix-{}.gif", std::process::id()));
    let mut data = Vec::new();
    {
        let mut enc = image::codecs::gif::GifEncoder::new(&mut data);
        for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
            enc.encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                2,
                2,
                image::Rgba(color),
            )))
            .unwrap();
        }
    }
    assert_eq!(data.pop(), Some(0x3b));
    data.extend_from_slice(b"\x2c\xff"); // incomplete third image descriptor
    std::fs::write(&p, data).unwrap();
    assert_eq!(load_still_or_animation(&p), (true, 2, 0));
    let _ = std::fs::remove_file(p);
}
#[test]
fn empty_load_reports_failure_to_the_view() {
    use std::{cell::Cell, rc::Rc};
    let mut app = TestApp::new();
    let loaded = Rc::new(Cell::new(None));
    let mut w = app.open_window(|_, _| {
        let v = AnimatedImage::default();
        let loaded = loaded.clone();
        v.on_loaded(move |ok| loaded.set(Some(ok)));
        v.load("");
        Host(v)
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    assert_eq!(loaded.get(), Some(false));
    assert!(w.read(|h, _| h.0.has_failed()));
}
