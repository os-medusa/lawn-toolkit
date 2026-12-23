// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    canvas_2d::{Canvas2D, ColorF, Composite},
    geometry::{PointF, RectF},
    path::Path,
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
fn retained_draws_keep_fractional_geometry_and_saved_state() {
    let mut c = Canvas2D::new(2., r(0., 0., 100., 100.));
    c.save();
    c.translate(7.25, 9.5);
    c.scale(2., 3.);
    c.set_global_alpha(0.5);
    c.fill_rect(r(1., 2., 4., 5.));
    assert_eq!(c.device_scale(), 2. * 6f64.sqrt());
    assert_eq!(c.bounds_of(0), Some(r(9.25, 15.5, 8., 15.)));
    c.restore();
    assert_eq!(c.global_alpha(), 1.);
    assert_eq!(c.device_scale(), 2.);
    c.fill_rect(r(0.25, 1., 3., 4.));
    assert_eq!(c.bounds_of(1), Some(r(0.25, 1., 3., 4.)));
    assert_eq!(c.len(), 2);
}
#[test]
fn dash_pairs_and_skia_exclusives() {
    let mut c = Canvas2D::new(1., r(0., 0., 10., 10.));
    c.set_line_dash(&[2., -1., 3.], 1.25);
    assert_eq!(c.line_dash(), (&[2., 0., 3., 2., 0., 3.][..], 1.25));
    c.set_line_dash(&[0.], 0.);
    assert_eq!(c.line_dash().0.len(), 0);
    assert!(c.set_composite(Composite::Multiply).is_err());
    assert!(c.clear_rect(r(0., 0., 1., 1.)).is_err());
    assert!(c.begin_group().is_err());
    assert!(c.blur_backdrop(&Path::new(), 5.).is_err());
    assert!(c.is_empty());
}
#[test]
fn clip_remains_in_canvas_space_and_a_singular_transform_draws_nothing() {
    let mut c = Canvas2D::new(1., r(0., 0., 100., 100.));
    c.translate(10., 0.);
    c.clip_to_rect(r(2., 5., 10., 20.)).unwrap();
    c.translate(2., 0.);
    assert_eq!(c.clip_bounds(), r(0., 5., 10., 20.));
    c.scale(0., 1.);
    c.fill_rect(r(0., 0., 4., 3.));
    assert!(c.is_empty());
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn native_canvas_replays_clipped_transformed_dashed_strokes() {
    use gpui::{Context, TestApp, Window, canvas, prelude::*};
    use std::{cell::Cell, rc::Rc};
    struct View(Rc<Cell<bool>>);
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let d = self.0.clone();
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let mut c = Canvas2D::new(w.scale_factor().into(), r(0., 0., 30., 30.));
                    c.set_fill_color(ColorF {
                        red: 1.,
                        ..Default::default()
                    });
                    c.fill_rect(r(0.5, 1., 20., 5.5));
                    c.clip_to_rect(r(0., 0., 30., 30.)).unwrap();
                    c.rotate(0.1);
                    c.set_line_width(3.);
                    c.set_line_dash(&[2., 4.], 0.5);
                    let mut p = Path::new();
                    p.move_to(PointF { x: 2., y: 10. });
                    p.line_to(PointF { x: 29., y: 11. });
                    c.stroke_path(&p);
                    c.paint(b.origin.into(), w).unwrap();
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
#[test]
fn gradient_pad_ends_are_independent_and_do_not_mutate_clip() {
    use lawn_toolkit::ui::canvas_2d::GradientStopF;
    let mut c = Canvas2D::new(2., r(0., 0., 50., 40.));
    let stops = [
        GradientStopF {
            offset: 0.,
            color: ColorF::default(),
        },
        GradientStopF {
            offset: 1.,
            color: ColorF {
                red: 1.,
                ..Default::default()
            },
        },
    ];
    let (a, b) = (PointF { x: 0., y: 30. }, PointF { x: 0., y: 10. });
    c.fill_linear_gradient(&stops, a, b, false, true).unwrap();
    assert_eq!(c.bounds_of(0), Some(r(0., 0., 50., 30.)));
    c.fill_linear_gradient(&stops, a, b, true, false).unwrap();
    assert_eq!(c.bounds_of(1), Some(r(0., 10., 50., 30.)));
    assert_eq!(c.clip_bounds(), r(0., 0., 50., 40.));
}
