// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Tests the Linux renderer's actual font machinery, not NoopTextSystem.
#![cfg(all(target_os = "linux", feature = "gallery-capture"))]
use gpui::{Context, IntoElement, Render, TestApp, Window, div, point, px};
use lawn_toolkit::ui::{
    font_file::{FontConfiguration, FontSample},
    geometry::Color,
    text_layout::{FontSpec, TextLayout},
};
struct Host;
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
#[test]
fn real_linux_font_registration_metrics_and_visual_rtl_caret() {
    let native = gpui_platform::current_platform(true);
    let mut app = TestApp::with_text_system(native.text_system());
    let mut win = app.open_window(|_, _| Host);
    win.update(|_, w, cx| {
        let conf = FontConfiguration::load().expect("fontconfig");
        let face = conf
            .match_family("DejaVu Sans", false, "en")
            .expect("installed sans face");
        let sample =
            FontSample::load(&face.path, face.index, cx).expect("register actual file in GPUI");
        let sm = sample
            .measure("Sample", px(15.), w)
            .expect("actual file family");
        let big = sample
            .measure("Sample", px(30.), w)
            .expect("actual file family");
        assert!(sm.width > px(0.) && sm.height > px(12.));
        assert!(big.width > sm.width * 1.8);
        if !sample.face.covers('龍') {
            assert!(sample.shape("龍", px(16.), Color::rgb(0), w).is_none());
        }
        let t = "אבג";
        let mut layout = TextLayout::new(
            t,
            FontSpec {
                family: face.family.clone(),
                ..Default::default()
            },
        );
        layout.begin_layout(w);
        layout.create_line(px(1000.), point(px(0.), px(0.)), w);
        layout.end_layout();
        let left = layout.cursor_to_x(0, t.len()).unwrap();
        let right = layout.cursor_to_x(0, 0).unwrap();
        assert!(
            right > left + px(1.),
            "RTL starts at right: left={left:?} right={right:?}"
        );
        assert_eq!(layout.x_to_cursor(0, left), Some(t.len()));
        assert_eq!(layout.x_to_cursor(0, right), Some(0));
    });
}

/// Upstream DrawsFormatsInTheirColours: assert actual window pixels, not paint calls.
#[test]
#[ignore = "requires a native WGPU adapter (hardware or lavapipe)"]
fn native_wgpu_draws_both_text_range_colours() {
    use gpui::{AppContext, HeadlessAppContext, ParentElement, Styled, canvas, rgb, size};
    use lawn_toolkit::ui::text_layout::TextFormatRange;
    use std::{cell::RefCell, rc::Rc, sync::Arc};
    struct Scene(Rc<RefCell<TextLayout>>);
    impl Render for Scene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let state = self.0.clone();
            div().size_full().bg(rgb(0xffffff)).child(
                canvas(
                    move |b, w, _| {
                        let mut l = state.borrow_mut();
                        l.begin_layout(w);
                        l.create_line(b.size.width, point(px(3.), px(3.)), w);
                        l.end_layout();
                        state.clone()
                    },
                    |b, l, w, cx| l.borrow().draw(b.origin, w, cx),
                )
                .size_full(),
            )
        }
    }
    let mut ctx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    let win = ctx
        .open_window(size(px(250.), px(70.)), |_, cx| {
            cx.new(|_| {
                let mut l = TextLayout::new(
                    "red green",
                    FontSpec {
                        family: "DejaVu Sans".into(),
                        point_size: 26.,
                        ..Default::default()
                    },
                );
                l.set_formats(vec![
                    TextFormatRange {
                        start: 0,
                        length: 3,
                        color: Some(Color::rgb(0xff0000)),
                        ..Default::default()
                    },
                    TextFormatRange {
                        start: 4,
                        length: 5,
                        color: Some(Color::rgb(0x00a000)),
                        underline: true,
                        ..Default::default()
                    },
                ]);
                Scene(Rc::new(RefCell::new(l)))
            })
        })
        .expect("headless Linux WGPU window");
    ctx.run_until_parked();
    ctx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
        .expect("native paint");
    let rgba = ctx.capture_screenshot(win.into()).expect("GPU screenshot");
    let red = rgba
        .pixels()
        .filter(|p| p[0] > 200 && p[1] < 80 && p[2] < 80)
        .count();
    let green = rgba
        .pixels()
        .filter(|p| p[1] > 120 && p[0] < 80 && p[2] < 80)
        .count();
    assert!(red > 10 && green > 10, "red={red}, green={green}");
    if let Some(path) = std::env::var_os("LAWN_TEXT_SCREENSHOT") {
        rgba.save(path).unwrap();
    }
}
