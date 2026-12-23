// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    geometry::{PointF, Rect, RectF},
    painter::PainterState,
};
fn r(x: f64, y: f64, width: f64, height: f64) -> RectF {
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
fn upstream_snapped_rect_fractional_and_subpixel() {
    let s = PainterState::new(1.5, r(0., 0., 500., 500.));
    assert_eq!(
        s.snapped_rect(r(10.33, 10.5, 180., 42.)),
        Rect {
            x: 16,
            y: 16,
            width: 270,
            height: 63
        }
    );
    assert_eq!(
        s.snapped_rect(r(0.4, 0., 10.2, 0.2)),
        Rect {
            x: 1,
            y: 0,
            width: 15,
            height: 1
        }
    );
}
#[test]
fn adjacent_pixel_centres_and_translated_clip() {
    let mut s = PainterState::new(2., r(0., 0., 500., 500.));
    assert_eq!(s.to_device(-0.25), -1);
    assert_eq!(s.to_device(0.25), 0);
    assert_eq!(s.border_width(0.1), 1);
    s.save();
    s.translate(p(5., 7.));
    s.clip(r(1., 3., 7., 9.)).unwrap();
    s.multiply_opacity(0.5);
    s.multiply_opacity(0.5);
    assert_eq!(s.opacity(), 0.25);
    assert_eq!(s.clip_bounds(), r(1., 3., 7., 9.));
    s.rotate(32., p(0., 0.));
    assert!(s.clip(r(0., 0., 1., 2.)).is_err());
    s.restore();
    assert_eq!(s.opacity(), 1.);
    assert_eq!(s.clip_bounds(), r(0., 0., 500., 500.));
    assert_eq!(s.offset(), p(0., 0.));
}
#[test]
fn base_geometry_roundtrips() {
    use lawn_toolkit::base::geometry as b;
    use lawn_toolkit::ui::geometry::{Margins, SizeF};
    let pt = p(-2.25, 1.5);
    assert_eq!(pt, PointF::from(b::PointF::from(pt)));
    let sz = SizeF {
        width: 1.75,
        height: 10.5,
    };
    assert_eq!(sz, SizeF::from(b::SizeF::from(sz)));
    let rr = r(-10.25, 0.5, 20., 35.5);
    assert_eq!(rr, RectF::from(b::RectF::from(rr)));
    let ri = Rect {
        x: -10,
        y: 1,
        width: 20,
        height: 35,
    };
    assert_eq!(ri, Rect::from(b::Rect::from(ri)));
    let edge = Margins {
        left: 1.,
        top: 2.,
        right: 3.,
        bottom: 4.,
    };
    assert_eq!(edge, Margins::from(b::InsetsF::from(edge)));
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn native_canvas_paints_with_clips_transforms_and_native_shadow() {
    use gpui::{Context, TestApp, Window, canvas, prelude::*};
    use lawn_toolkit::ui::{
        geometry::Color,
        painter::{Corners, Painter, RoundedShape},
    };
    use std::{cell::Cell, rc::Rc};
    struct View(Rc<Cell<bool>>);
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let done = self.0.clone();
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    let mut v = Painter::new(w);
                    v.translate(b.origin.into());
                    v.clip(r(0., 0., 100., 100.)).unwrap();
                    let black = Color::rgb(0);
                    v.draw_shadow(r(10., 10., 30., 25.), 4., 2., black, p(0., 2.))
                        .unwrap();
                    v.draw_rounded_rect(
                        r(10., 10., 30., 25.),
                        RoundedShape {
                            radius: 5.,
                            inset: 1.,
                            corners: Corners::Continuous,
                        },
                        Color::rgb(0xffffff),
                        1.,
                        black,
                    )
                    .unwrap();
                    v.save();
                    v.rotate(7., p(20., 20.));
                    v.fill_rect(r(3., 1., 8., 5.), black).unwrap();
                    v.draw_line(p(1., 5.), p(15., 20.), black, 2.).unwrap();
                    v.restore();
                    v.fill_ellipse(r(10., 10., 5., 8.), black).unwrap();
                    done.set(true);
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
