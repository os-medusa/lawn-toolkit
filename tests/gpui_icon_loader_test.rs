// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{ImageSource, TestApp};
use lawn_toolkit::ui::{
    geometry::Color,
    icon_loader::{preload_theme_icons, source},
    icon_theme_lookup::Resolved,
    image::Image,
};
use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
#[test]
fn preloaded_batch_is_ready_in_same_cache_used_by_actual_window() {
    let p = std::env::temp_dir().join(format!("lawn-cache-test-{}.png", std::process::id()));
    let mut img = Image::new(12, 12);
    img.set_pixel(6, 6, Color::from_argb(0xffff0000));
    img.save_png(&p);
    let mut app = TestApp::new();
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    app.update(|cx| {
        preload_theme_icons(
            "theme",
            &[p.display().to_string(), p.display().to_string()],
            12,
            1.,
            cx,
            move || {
                flag.store(true, Ordering::SeqCst);
            },
        )
    });
    app.run_until_parked();
    assert!(done.load(Ordering::SeqCst));
    let mut w = app.open_window(|_, _| gpui::Empty);
    w.update(|_, w, cx| {
        let s = source(
            Resolved {
                path: p.clone(),
                ..Default::default()
            },
            12,
            12,
        );
        let ImageSource::Custom(get) = s else {
            panic!("asset expected")
        };
        let v = get(w, cx).unwrap().unwrap();
        assert_eq!(v.size(0).width.0, 12);
        assert_eq!(
            &v.as_bytes(0).unwrap()[(6 * 12 + 6) * 4..][..4],
            &[0, 0, 255, 255]
        );
    });
    let _ = fs::remove_file(p);
}
#[test]
fn iconimage_preload_is_synchronous_and_silhouette_is_applied_after_resolution() {
    use gpui::{Context, Render, Window, canvas, prelude::*};
    use lawn_toolkit::ui::{icon::IconImage, icon_loader::source_for};
    use std::{cell::Cell, rc::Rc};
    struct Host(ImageSource, Rc<Cell<Option<[u8; 4]>>>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let src = self.0.clone();
            let hit = self.1.clone();
            canvas(
                move |_, w, cx| {
                    if let ImageSource::Custom(f) = &src
                        && let Some(Ok(image)) = f(w, cx)
                    {
                        let p = &image.as_bytes(0).unwrap()[..4];
                        hit.set(Some(p.try_into().unwrap()));
                    }
                },
                |_, _, _, _| {},
            )
            .size_full()
        }
    }
    let p = std::env::temp_dir().join(format!("lawn-mask-test-{}.png", std::process::id()));
    let mut i = Image::new(8, 8);
    i.set_pixel(0, 0, Color::from_argb(0x80ff0000));
    i.save_png(&p);
    let mut app = TestApp::new();
    app.update(|cx| {
        lawn_toolkit::ui::init(cx);
        assert!(IconImage::preload(p.to_str().unwrap(), 16, cx));
        assert!(!IconImage::preload(p.to_str().unwrap(), 0, cx))
    });
    let hit = Rc::new(Cell::new(None));
    let mut w = app.open_window(|_, _| {
        Host(
            source_for(
                Resolved {
                    path: p.clone(),
                    ..Default::default()
                },
                8,
                8,
                Some(Color::from_argb(0x8000ff00)),
                false,
            ),
            hit.clone(),
        )
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    assert_eq!(hit.get(), Some([0, 255, 0, 64]));
    let _ = fs::remove_file(p);
}
#[test]
fn undecodable_provider_image_uses_its_fallback_file() {
    use gpui::{Context, Render, Window, canvas, prelude::*};
    use lawn_toolkit::ui::icon_loader::provider_source;
    use std::{cell::Cell, rc::Rc};
    struct H(ImageSource, Rc<Cell<bool>>);
    impl Render for H {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let input = self.0.clone();
            let ready = self.1.clone();
            canvas(
                move |_, w, cx| {
                    if let ImageSource::Custom(f) = &input
                        && let Some(Ok(i)) = f(w, cx)
                    {
                        ready.set(
                            i.as_bytes(0)
                                .is_some_and(|v| v.starts_with(&[0, 0, 255, 255])),
                        );
                    }
                },
                |_, _, _, _| {},
            )
            .size_full()
        }
    }
    let d = std::env::temp_dir().join(format!("lawn-icon-fallback-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    let bad = d.join("bad.png");
    fs::write(&bad, b"broken").unwrap();
    let ok = d.join("ok.png");
    let mut i = Image::new(1, 1);
    i.set_pixel(0, 0, Color::from_argb(0xffff0000));
    i.save_png(&ok);
    let mut a = TestApp::new();
    let state = Rc::new(Cell::new(false));
    let mut w = a.open_window(|_, _| {
        H(
            provider_source(
                Some(Resolved {
                    path: bad.clone(),
                    ..Default::default()
                }),
                Some(Resolved {
                    path: ok.clone(),
                    ..Default::default()
                }),
                16,
            )
            .unwrap(),
            state.clone(),
        )
    });
    for _ in 0..4 {
        w.draw();
        a.run_until_parked();
    }
    assert!(state.get());
    let _ = fs::remove_dir_all(d);
}

#[test]
fn icon_image_uses_native_snapped_provider_bounds_at_two_scales() {
    use gpui::{Context, Render, Window, div, prelude::*, px};
    use lawn_toolkit::ui::icon::IconImage;
    struct Host(IconImage);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().relative().child(
                div()
                    .absolute()
                    .left(px(10.5))
                    .top(px(20.5))
                    .size(px(8.))
                    .child(self.0.element(cx)),
            )
        }
    }
    let p = std::env::temp_dir().join(format!("lawn-icon-snap-{}.png", std::process::id()));
    let mut i = Image::new(8, 8);
    i.bits_mut().fill(0xff00ff00);
    i.save_png(&p);
    let mut app = TestApp::new();
    app.update(|cx| {
        lawn_toolkit::ui::init(cx);
        assert!(IconImage::preload(p.to_str().unwrap(), 8, cx));
    });
    let mut w = app.open_window(|_, _| Host(IconImage::new(p.to_str().unwrap(), 8)));
    w.simulate_scale_factor_change(1.);
    assert_eq!(w.update(|_, window, _| window.scale_factor()), 1.);
    w.draw();
    app.run_until_parked();
    w.draw();
    let sprites = w.update(|_, window, _| window.painted_sprites());
    // GPUI rounds layout metrics and edges toward zero on half ties,
    // before Window::paint_image even receives the bounds.
    let wanted = gpui::Bounds::new(
        gpui::point(gpui::ScaledPixels(10.), gpui::ScaledPixels(20.)),
        gpui::size(gpui::ScaledPixels(8.), gpui::ScaledPixels(8.)),
    );
    let prefix = format!("polychrome {wanted:?} ");
    assert!(
        sprites.iter().any(|s| s.starts_with(&prefix)),
        "{sprites:?}"
    );

    // At 2x the same 8 px provider pixmap is stretched over 16 device pixels,
    // as upstream intended for a view larger than its provider image.
    w.simulate_scale_factor_change(2.);
    w.draw();
    app.run_until_parked();
    w.draw();
    let sprites = w.update(|_, window, _| window.painted_sprites());
    let wanted = gpui::Bounds::new(
        gpui::point(gpui::ScaledPixels(21.), gpui::ScaledPixels(41.)),
        gpui::size(gpui::ScaledPixels(16.), gpui::ScaledPixels(16.)),
    );
    let prefix = format!("polychrome {wanted:?} ");
    assert!(
        sprites.iter().any(|s| s.starts_with(&prefix)),
        "{sprites:?}"
    );
    let _ = std::fs::remove_file(p);
}
