// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    bitmap::{Bitmap, Format},
    bitmap_painter::{BitmapPainter, CompositionMode},
    blurred_copy::BlurredCopy,
    fast_blur::FastBlurredCopy,
    geometry::{Color, PointF, RectF},
    multi_effect_blur::{multi_effect_blur_levels, texture_length},
    path::{LineCap, LineJoin},
};
fn rect(x: f64, y: f64, width: f64, height: f64) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
#[test]
fn transformed_fill_clear_clipping_and_detached_target() {
    let mut b = Bitmap::new(20, 20, Format::Argb32Premultiplied);
    let orig = b.clone();
    {
        let mut painter = BitmapPainter::new(&mut b);
        painter.scale(2., 2.);
        painter.fill_rect(rect(1., 1., 3., 3.), Color::from_argb(0xffff0000));
    }
    assert_eq!(b.pixel(2, 2), 0xffff0000);
    assert_eq!(b.pixel(7, 7), 0xffff0000);
    assert_eq!(b.pixel(8, 8), 0);
    assert_eq!(orig.pixel(2, 2), 0);
    {
        let mut painter = BitmapPainter::new(&mut b);
        painter.set_composition_mode(CompositionMode::Clear);
        painter.clip_rect(rect(2., 2., 2., 2.));
        painter.fill(Color::from_argb(0xff000000));
    }
    assert_eq!(b.pixel(3, 3), 0);
    assert_eq!(b.pixel(4, 4), 0xffff0000);
}
#[test]
fn polygon_line_blit_modes_and_alpha() {
    let mut b = Bitmap::new(10, 10, Format::Rgba8888Premultiplied);
    let mut src = Bitmap::new(2, 2, Format::Argb32Premultiplied);
    src.fill(0x80008000);
    {
        let mut q = BitmapPainter::new(&mut b);
        q.draw_polygon(
            &[p(1., 1.), p(8., 1.), p(8., 8.), p(1., 8.)],
            Some(Color::from_argb(0xff000000)),
            Some(Color::from_argb(0xffffffff)),
            1.,
            LineJoin::Bevel,
        );
    }
    assert_eq!(b.pixel(4, 4), 0xff000000);
    {
        let mut q = BitmapPainter::new(&mut b);
        q.set_composition_mode(CompositionMode::Source);
        q.draw_bitmap_at(p(3., 3.), &src);
        q.draw_line(
            p(0., 0.5),
            p(6., 0.5),
            Color::from_argb(0xffff0000),
            1.,
            LineCap::Butt,
        );
    }
    assert_eq!(b.pixel(3, 3), 0x80008000);
    assert_eq!(b.pixel(4, 4), 0x80008000);
    assert_eq!(b.pixel(3, 0), 0xffff0000);
    let mut alpha = Bitmap::new(5, 2, Format::Alpha8);
    {
        let mut q = BitmapPainter::new(&mut alpha);
        q.save();
        q.set_opacity(0.5);
        q.fill(Color::from_argb(0xffffffff));
        q.restore();
        q.fill_rect(rect(1., 0., 1., 1.), Color::from_argb(0xffffffff));
    }
    assert_eq!(alpha.alpha(0, 0), 128);
    assert_eq!(alpha.alpha(1, 0), 255);
}
#[test]
fn upstream_effect_weights_bounds_and_level_transitions() {
    let b = BlurredCopy::default();
    assert_eq!(
        b.visual_rect(rect(0., 0., 10., 12.)),
        rect(-6., -6., 22., 24.)
    );
    assert_eq!(b.level_sizes(10., 12., 1.), [(22, 24), (16, 16), (8, 8)]);
    assert!((b.weights().iter().sum::<f64>() - 1.).abs() < 1e-12);
    for (r, n) in [(2., 1), (2.1, 2), (8., 2), (9., 3), (32., 4), (33., 5)] {
        assert_eq!(multi_effect_blur_levels(r), n)
    }
    let f = FastBlurredCopy::new(64.);
    assert_eq!(
        f.level_sizes(63., 32., 1.),
        [(63, 32), (32, 16), (16, 8), (8, 4), (4, 2), (2, 1)]
    );
    assert!((f.weights().iter().sum::<f64>() - 1.).abs() < 1e-12);
    assert_eq!(texture_length(16.1, 1.5), 26);
}
#[test]
fn stroke_width_scales_with_the_original_canvas_matrix() {
    let mut b = Bitmap::new(12, 12, Format::Argb32Premultiplied);
    {
        let mut painter = BitmapPainter::new(&mut b);
        painter.scale(2., 2.);
        painter.draw_line(
            p(1., 3.),
            p(5., 3.),
            Color::from_argb(0xffffffff),
            2.,
            LineCap::Butt,
        );
    }
    for y in 4..8 {
        assert_eq!(b.pixel(5, y), 0xffffffff);
    }
    assert_eq!(b.pixel(5, 3), 0);
}
