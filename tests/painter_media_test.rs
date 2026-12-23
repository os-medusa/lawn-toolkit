// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    geometry::{PointF, RectF, SizeF},
    glyph_run::{FontMetrics, pixel_size_for_points},
    masked_layer::{FillMode, MaskedLayerItem},
    view_underlay::{Kind, UnderlayUniform, ViewUnderlay},
};
fn r(x: f64, y: f64, width: f64, height: f64) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}
#[test]
fn original_point_rounding_and_metrics() {
    assert_eq!(pixel_size_for_points(10.), 13.);
    assert_eq!(pixel_size_for_points(11.625), 16.);
    assert_eq!(pixel_size_for_points(0.01), 1.);
    let m = FontMetrics {
        pixel_size: 13.,
        ascent_f: 10.49,
        descent_f: 2.49,
    };
    assert_eq!(m.height(), 12);
    assert_eq!(m.overline_pos(), 11);
    assert_eq!(m.strike_out_pos(), 3);
}
#[test]
fn upstream_image_fit_truncates_and_crop_rounds_source_inwards() {
    let s = SizeF {
        width: 99.,
        height: 40.,
    };
    let a = MaskedLayerItem {
        rect: r(2., 3., 50., 50.),
        fill_mode: FillMode::PreserveAspectCrop,
        ..Default::default()
    }
    .placement(s)
    .unwrap();
    assert_eq!(a.source, r(30., 0., 40., 40.));
    assert_eq!(a.target, r(2., 3., 50., 50.));
    assert_eq!(a.image_bounds, r(-35.5, 3., 123.75, 50.));
    let b = MaskedLayerItem {
        rect: r(2., 3., 50., 50.),
        fill_mode: FillMode::PreserveAspectFit,
        ..Default::default()
    }
    .placement(s)
    .unwrap();
    assert_eq!(b.target.x, 2.);
    assert_eq!(b.target.y, 17.);
    assert!((b.target.height - 50. / 99. * 40.).abs() < 1e-10);
}
#[test]
fn underlay_uniforms_transform_pairs_only_and_never_fake_glass() {
    let u = UnderlayUniform {
        kind: Kind::Points,
        values: vec![1., 2., 3.],
        ..Default::default()
    };
    assert_eq!(
        u.device_values(5., |p| PointF {
            x: p.x + 10.,
            y: p.y * 2.
        }),
        [11., 4., 3.]
    );
    assert_eq!(
        UnderlayUniform {
            kind: Kind::Lengths,
            ..u
        }
        .device_values(2., |p| p),
        [2., 4., 6.]
    );
    assert!(ViewUnderlay::default().render().is_err());
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn native_glyphs_share_cluster_cache_across_colours_and_have_stable_advances() {
    use gpui::{Context, TestApp, Window, canvas, prelude::*};
    use lawn_toolkit::ui::{
        geometry::Color,
        glyph_run::{FontSpec, GlyphCluster, GlyphRenderer},
        painter::Painter,
    };
    use std::{cell::Cell, rc::Rc};
    struct View(Rc<Cell<bool>>);
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let d = self.0.clone();
            canvas(
                |_, _, _| (),
                move |_, _, w, _| {
                    let spec = FontSpec::default();
                    let mut glyph = GlyphRenderer::new(spec.clone(), 1.);
                    assert_eq!(FontMetrics::new(&spec, w).pixel_size, 13.);
                    let width = glyph.advance("A", w).unwrap();
                    assert_eq!(glyph.advance("A", w).unwrap(), width);
                    let mut p = Painter::new(w);
                    let runs = [
                        GlyphCluster { text: "A", x: 1.2 },
                        GlyphCluster {
                            text: "e\u{301}",
                            x: 15.25,
                        },
                    ];
                    for c in [Color::rgb(0), Color::rgb(0xffffff)] {
                        glyph.draw(&mut p, c, 20.5, &runs).unwrap();
                    }
                    assert_eq!(glyph.cached_clusters(), 2);
                    glyph.clear_cache();
                    assert_eq!(glyph.cached_clusters(), 0);
                    d.set(true);
                },
            )
            .size_full()
        }
    }
    let mut app = TestApp::new();
    let done = Rc::new(Cell::new(false));
    let d = done.clone();
    let mut w = app.open_window(move |_, _| View(d));
    w.draw();
    assert!(done.get());
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn native_masked_sprite_tinted_svg_and_rounded_gradient() {
    use gpui::{Context, TestApp, Window, canvas, prelude::*};
    use lawn_toolkit::ui::{
        canvas_2d::{Canvas2D, ColorF, GradientStopF},
        geometry::Color,
        painter::{Corners, Painter},
        path::LinearGradient,
    };
    use std::{cell::Cell, rc::Rc};
    const SVG:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#;
    struct View(Rc<Cell<bool>>);
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let d = self.0.clone();
            canvas(
                |_, _, cx| {
                    gpui::Image::from_bytes(gpui::ImageFormat::Svg, SVG.to_vec())
                        .to_image_data(cx.svg_renderer())
                        .unwrap()
                },
                move |_, img, w, cx| {
                    let item = MaskedLayerItem {
                        rect: r(0., 0., 20., 15.),
                        radius: 4.,
                        fill_mode: FillMode::PreserveAspectCrop,
                        ..Default::default()
                    };
                    item.paint(img.clone(), w).unwrap();
                    assert!(
                        MaskedLayerItem {
                            continuous_corners: true,
                            ..item
                        }
                        .paint(img.clone(), w)
                        .is_err()
                    );
                    let mut p = Painter::new(w);
                    p.draw_image(img.clone(), r(30., 0., 20., 10.)).unwrap();
                    p.draw_svg_tinted(
                        "wave5-fish.svg",
                        Some(SVG),
                        r(0., 20., 16., 16.),
                        Color::rgb(0xff0000),
                        cx,
                    )
                    .unwrap();
                    let bounds = r(25., 20., 24., 22.);
                    let grad = LinearGradient::vertical(
                        bounds,
                        Color::rgb(0xff0000),
                        Color::rgb(0x00ff00),
                    );
                    p.fill_rounded_rect_gradient(bounds, 3., &grad, Corners::Circular)
                        .unwrap();
                    let mut list = Canvas2D::new(1., r(0., 0., 48., 48.));
                    let stops = [
                        GradientStopF {
                            offset: 0.,
                            color: ColorF::default(),
                        },
                        GradientStopF {
                            offset: 1.,
                            color: ColorF {
                                green: 1.,
                                ..Default::default()
                            },
                        },
                    ];
                    list.fill_linear_gradient(
                        &stops,
                        PointF { x: 0., y: 4. },
                        PointF { x: 0., y: 40. },
                        false,
                        false,
                    )
                    .unwrap();
                    list.draw_bitmap(img, r(2., 2., 12., 24.), false).unwrap();
                    list.paint(PointF { x: 50., y: 0. }, w).unwrap();
                    d.set(true);
                },
            )
            .size_full()
        }
    }
    let mut app = TestApp::new();
    let d = Rc::new(Cell::new(false));
    let out = d.clone();
    let mut w = app.open_window(move |_, _| View(out));
    w.draw();
    assert!(d.get());
    // Inspect actual primitives in the last GPUI frame, not only the view's state.
    w.update(|_, window, _| {
        let scale = window.scale_factor();
        let quads = window.painted_quads();
        for (x, y, width, height) in [(25., 20., 24., 22.), (50., 4., 48., 36.)] {
            let expected = gpui::Bounds::new(
                gpui::point(gpui::px(x), gpui::px(y)),
                gpui::size(gpui::px(width), gpui::px(height)),
            )
            .scale(scale);
            assert!(
                quads.iter().any(|q| q.bounds == expected),
                "missing gradient quad at {expected:?}"
            );
        }
    });
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn native_cached_subtree_renders_again_after_child_invalidates() {
    use gpui::{Context, Entity, StyleRefinement, TestApp, Window, div, prelude::*};
    use lawn_toolkit::ui::layer::cached_subtree;
    use std::{cell::Cell, rc::Rc};
    struct Child(Rc<Cell<u32>>);
    impl Render for Child {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div().size_full().bg(gpui::red())
        }
    }
    struct Parent(Entity<Child>);
    impl Render for Parent {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(cached_subtree(
                self.0.clone(),
                StyleRefinement::default().size_full(),
            ))
        }
    }
    let mut app = TestApp::new();
    let count = Rc::new(Cell::new(0));
    let n = count.clone();
    let mut w = app.open_window(move |_, cx| Parent(cx.new(|_| Child(n))));
    w.draw();
    let initial = count.get();
    assert!(initial > 0);
    w.update(|v, _, cx| v.0.update(cx, |_, cx| cx.notify()));
    w.draw();
    assert!(count.get() > initial);
}
