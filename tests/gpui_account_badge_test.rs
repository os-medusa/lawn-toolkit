// SPDX-License-Identifier: BSD-3-Clause
#![cfg(all(
    feature = "gpui-test-support",
    target_os = "linux",
    feature = "gallery-capture"
))]
use gpui::{
    AppContext, Context, HeadlessAppContext, IntoElement, ObjectFit, ParentElement, Render, Styled,
    StyledImage, Window, div, px, size,
};
use lawn_toolkit::ui::{self, geometry::Color, user_avatar::account_badge};
use std::{path::PathBuf, sync::Arc};
struct Host {
    old: bool,
    path: Option<PathBuf>,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let badge = if self.old {
            let d = div()
                .size(px(16.))
                .rounded_full()
                .overflow_hidden()
                .bg(gpui::rgb(0x516b96));
            if let Some(path) = self.path.clone() {
                d.child(gpui::img(path).size_full().object_fit(ObjectFit::Cover))
                    .into_any_element()
            } else {
                d.into_any_element()
            }
        } else {
            account_badge(px(16.), Color::rgb(0x516b96), self.path.clone()).into_any_element()
        };
        div().size_full().p(px(10.)).child(badge)
    }
}
#[test]
fn account_badge_legacy_pixel_parity_local_load_and_missing_path() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("image.png");
    let missing = tmp.path().join("missing.png");
    let mut fixture = image::RgbaImage::new(40, 20);
    for (x, _y, p) in fixture.enumerate_pixels_mut() {
        *p = if x < 20 {
            image::Rgba([240, 80, 48, 255])
        } else {
            image::Rgba([48, 96, 240, 128])
        };
    }
    fixture.save(&path).unwrap();
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let win = cx
        .open_window(size(px(60.), px(50.)), |_, cx| {
            cx.new(|_| Host {
                old: true,
                path: None,
            })
        })
        .unwrap();
    let mut captures = 0;
    for scale in [1., 1.5, 2.] {
        cx.simulate_window_scale_factor_change(win.into(), scale);
        for (tag, path) in [
            ("fallback", None),
            ("missing", Some(missing.clone())),
            ("ready", Some(path.clone())),
        ] {
            let mut original = None;
            for old in [true, false] {
                win.update(&mut cx, |h, _, cx| {
                    h.old = old;
                    h.path = path.clone();
                    cx.notify();
                })
                .unwrap();
                for _ in 0..3 {
                    cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                        .unwrap();
                    cx.run_until_parked();
                }
                let img = cx.capture_screenshot(win.into()).unwrap();
                if tag == "ready" {
                    let p =
                        img.get_pixel((14. * scale).round() as u32, (18. * scale).round() as u32);
                    assert!(p[0] > p[2].saturating_add(50), "asset did not load {p:?}");
                }
                if old {
                    original = Some(img.into_raw());
                } else {
                    assert_eq!(
                        original.as_ref().unwrap(),
                        img.as_raw(),
                        "{tag} scale {scale}"
                    );
                }
                captures += 1;
            }
        }
    }
    assert_eq!(captures, 18);
}
