// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The original GlyphRunTest.StretchesAboutAnOrigin, plus a native rotation.
#![cfg(all(target_os = "linux", feature = "gallery-capture"))]
use gpui::{
    AppContext, Context, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window,
    canvas, div, px, rgb, size,
};
use lawn_toolkit::ui::{
    geometry::{Color, PointF, SizeF},
    glyph_run::{FontSpec, GlyphCluster, GlyphRenderer},
    painter::Painter,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
#[derive(Copy, Clone)]
enum Mode {
    Normal,
    Stretch,
    Rotate,
}
struct Draw {
    mode: Mode,
    renderer: Rc<RefCell<GlyphRenderer>>,
}
impl Render for Draw {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let renderer = self.renderer.clone();
        div().size_full().bg(rgb(0xffffff)).child(
            canvas(
                move |_, _, _| renderer.clone(),
                move |_, renderer, w, cx| {
                    let mut p = Painter::new(w);
                    let scale = p.scale();
                    p.translate(PointF {
                        x: 20. / scale,
                        y: 15. / scale,
                    });
                    let pivot = PointF { x: 10., y: 10. };
                    let baseline = 35.;
                    let mut renderer = renderer.borrow_mut();
                    let c = Color::rgb(0xff0000);
                    let clusters = [GlyphCluster { text: "H", x: 20. }];
                    match mode {
                        Mode::Normal => renderer.draw(&mut p, c, baseline, &clusters).unwrap(),
                        Mode::Stretch => renderer
                            .draw_stretched(
                                &mut p,
                                c,
                                baseline,
                                &clusters,
                                SizeF {
                                    width: 2.,
                                    height: 3.,
                                },
                                pivot,
                                cx,
                            )
                            .unwrap(),
                        Mode::Rotate => {
                            p.rotate(
                                90.,
                                PointF {
                                    x: 50. / scale,
                                    y: 40. / scale,
                                },
                            );
                            renderer
                                .draw_stretched(
                                    &mut p,
                                    c,
                                    baseline,
                                    &clusters,
                                    SizeF {
                                        width: 1.,
                                        height: 1.,
                                    },
                                    pivot,
                                    cx,
                                )
                                .unwrap();
                        }
                    }
                },
            )
            .size_full(),
        )
    }
}
#[test]
#[ignore = "needs an actual Linux WGPU adapter (including lavapipe)"]
fn native_cluster_stretch_and_rotation_respect_device_pivots() {
    let mut app = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    let renderer = Rc::new(RefCell::new(GlyphRenderer::new(
        FontSpec {
            family: "DejaVu Sans Mono".into(),
            point_size: 11.,
            bold: false,
            italic: false,
        },
        1.,
    )));
    let mut results = Vec::new();
    for mode in [Mode::Normal, Mode::Stretch, Mode::Rotate] {
        let r = renderer.clone();
        let win = app
            .open_window(size(px(200.), px(150.)), move |_, cx| {
                cx.new(|_| Draw { mode, renderer: r })
            })
            .expect("actual native GPUI window");
        app.run_until_parked();
        app.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
            .expect("native paint");
        let image = app.capture_screenshot(win.into()).unwrap();
        let mut bound = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (x, y, p) in image.enumerate_pixels() {
            if p[0] > 180 && p[1] < 100 && p[2] < 100 {
                let (x, y) = (x as i32, y as i32);
                bound = [
                    bound[0].min(x),
                    bound[1].min(y),
                    bound[2].max(x),
                    bound[3].max(y),
                ];
            }
        }
        assert!(
            bound[0] < bound[2] && bound[1] < bound[3],
            "actual red glyph pixels: {bound:?}"
        );
        if let Some(dir) = std::env::var_os("LAWN_GLYPH_TRANSFORM_SCREENSHOTS") {
            let path = std::path::Path::new(&dir).join(format!("transform-{}.png", results.len()));
            image.save(path).unwrap();
        }
        results.push(bound);
    }
    let [a, b, d]: [[i32; 4]; 3] = results.try_into().unwrap();
    let w = |b: [i32; 4]| b[2] - b[0] + 1;
    let h = |b: [i32; 4]| b[3] - b[1] + 1;
    let near = |x: i32, y: i32| {
        assert!(
            (x - y).abs() <= 3,
            "{x} != {y}, actual bounds {a:?} {b:?} {d:?}"
        )
    };
    // Source stretch pivot = rounded device Painter offset (20,15) + (10,10).
    near(w(b), 2 * w(a));
    near(h(b), 3 * h(a));
    near(b[0] - 30, 2 * (a[0] - 30));
    near(b[1] - 25, 3 * (a[1] - 25));
    // Painter rotates about the absolute device point (70,55) clockwise.
    near(w(d), h(a));
    near(h(d), w(a));
    near(d[0], 70 - (a[3] - 55));
    near(d[1], 55 + a[0] - 70);
    assert_eq!(
        renderer.borrow().cached_clusters(),
        1,
        "colour and matrix are not shape cache keys"
    );
}
