// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Context, IntoElement, ParentElement, Render, Styled, TestApp, Window, div, px};
use lawn_toolkit::ui::{self, avatar::avatar, raster_image::RasterImage};
use std::time::Duration;

#[derive(Clone, Copy)]
enum Mode {
    Fallback,
    Invalid,
    Ready,
}
fn ready_image() -> RasterImage {
    let mut words = Vec::new();
    for _ in 0..40 {
        for x in 0..80 {
            words.push(if x < 40 { 0xfff05030 } else { 0xff3060f0 });
        }
    }
    RasterImage::new(80, 40, words, false)
}
struct Host {
    mode: Mode,
    image: RasterImage,
}
impl Host {
    fn new() -> Self {
        Self {
            mode: Mode::Fallback,
            image: ready_image(),
        }
    }
}
impl Render for Host {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let invalid = RasterImage::default();
        let picture = match self.mode {
            Mode::Fallback => None,
            Mode::Invalid => Some(&invalid),
            Mode::Ready => Some(&self.image),
        };
        div().size_full().p(px(10.)).child(avatar(
            "account-avatar",
            "Demo user",
            "DU",
            40.,
            picture,
            w,
            cx,
        ))
    }
}
#[gpui::test]
fn avatar_actual_accessibility_has_one_passive_named_image_in_all_states(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(ui::init);
    let (host, v) = cx.add_window_view(|_, _| Host::new());
    v.simulate_accessibility_activation();
    for mode in [Mode::Fallback, Mode::Invalid, Mode::Ready] {
        v.update(|w, cx| {
            host.update(cx, |h, cx| {
                h.mode = mode;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        let tree = v.update(|w, _| w.debug_a11y_tree_json().unwrap());
        let json: serde_json::Value = serde_json::from_str(&tree).unwrap();
        let images = json["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|n| n["aria"]["role"] == "Image")
            .collect::<Vec<_>>();
        assert_eq!(images.len(), 1, "{tree}");
        assert_eq!(images[0]["aria"]["label"], "Demo user");
        assert!(
            !images[0]["aria"]["on_action"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        );
    }
}
#[test]
fn avatar_invalid_and_ready_images_have_no_idle_animation() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut w = app.open_window(|_, _| Host::new());
    for mode in [Mode::Fallback, Mode::Invalid, Mode::Ready] {
        w.update(|h, _, cx| {
            h.mode = mode;
            cx.notify();
        });
        w.draw();
        for _ in 0..3 {
            app.advance_clock(Duration::from_millis(200));
            assert_eq!(w.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
        }
    }
}
#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn avatar_real_offscreen_fallback_and_cover_crop_at_fractional_scales() {
    use gpui::{AppContext, HeadlessAppContext, size};
    use lawn_toolkit::ui::theme::Theme;
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let win = cx
        .open_window(size(px(100.), px(100.)), |_, cx| cx.new(|_| Host::new()))
        .unwrap();
    let mut captures = 0;
    for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
        cx.update(|cx| Theme::set_current(theme, cx));
        for scale in [1., 1.5, 2.] {
            cx.simulate_window_scale_factor_change(win.into(), scale);
            let mut fallback = None;
            for (tag, mode) in [
                ("fallback", Mode::Fallback),
                ("invalid", Mode::Invalid),
                ("ready", Mode::Ready),
            ] {
                win.update(&mut cx, |h, _, cx| {
                    h.mode = mode;
                    cx.notify();
                })
                .unwrap();
                cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
                let image = cx.capture_screenshot(win.into()).expect("native GPU image");
                if let Some(dir) = std::env::var_os("LAWN_AVATAR_SCREENSHOT_DIR") {
                    image
                        .save(
                            std::path::PathBuf::from(dir)
                                .join(format!("avatar-dark{dark}-{tag}-{scale}.png")),
                        )
                        .unwrap();
                }
                let sample = |x: f32, y: f32| {
                    *image.get_pixel((x * scale).round() as u32, (y * scale).round() as u32)
                };
                assert_eq!(
                    sample(11., 11.),
                    sample(0., 0.),
                    "outer circle corner clipped"
                );
                match mode {
                    Mode::Fallback => fallback = Some(image.into_raw()),
                    Mode::Invalid => assert_eq!(
                        fallback.as_ref().unwrap(),
                        image.as_raw(),
                        "invalid image uses identical fallback"
                    ),
                    Mode::Ready => {
                        let l = sample(20., 30.);
                        let r = sample(40., 30.);
                        let top = sample(25., 13.);
                        assert!(
                            l[0] > l[2] && r[2] > r[0],
                            "cover preserves red/blue halves {l:?} {r:?}"
                        );
                        assert!(
                            top[0] > top[2],
                            "wide photo fills circle vertically with cover: {top:?}"
                        );
                    }
                }
                captures += 1;
            }
        }
    }
    assert_eq!(captures, 18);
    println!("UserAvatar: {captures} real GPU screenshots, fallback parity and crop verified");
}
