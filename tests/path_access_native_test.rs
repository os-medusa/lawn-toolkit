// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Bounds, TestApp, Window, canvas, point, prelude::*, px, size};
use lawn_toolkit::ui::{
    geometry::{Color, PointF, RectF},
    painter::Painter,
    path::Path,
};
struct Shape;
impl Render for Shape {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            |_, _, w, _| {
                let mut p = Path::new();
                p.add_rounded_rect(
                    RectF {
                        x: 5.,
                        y: 7.,
                        width: 60.,
                        height: 44.,
                    },
                    9.,
                    9.,
                );
                let mut painter = Painter::new(w);
                painter.translate(PointF { x: 5., y: 3. });
                painter.fill_path(&p, Color::rgb(0xabcdef)).unwrap();
                let mut e = Path::new();
                e.add_ellipse(RectF {
                    x: 0.,
                    y: 0.,
                    width: 30.,
                    height: 44.,
                });
                painter.fill_path(&e, Color::rgb(0x123456)).unwrap();
                let mut large = Path::new();
                large.add_rect(RectF {
                    x: 1e15 + 4.,
                    y: 1e15 + 5.,
                    width: 24.,
                    height: 12.,
                });
                let converted = large
                    .gpui_fill_scaled(2., PointF { x: -1e15, y: -1e15 })
                    .unwrap();
                w.paint_path(converted, gpui::rgb(0x33));
            },
        )
        .size_full()
    }
}
#[test]
fn recognized_circular_contour_actually_submits_a_native_rounded_quad() {
    let mut a = TestApp::new();
    let mut w = a.open_window(|_, _| Shape);
    w.draw();
    w.update(|_, w, _| {
        let s = w.scale_factor();
        let target = Bounds::new(point(px(10.), px(10.)), size(px(60.), px(44.))).scale(s);
        let q = w.painted_quads();
        // GPUI splits a rounded quad into a rectangular interior and clipped
        // corner/edge strips. Its first primitive need not have a radius.
        assert!(
            q.iter()
                .any(|q| q.bounds == target && q.corner_radii.top_left == px(9.).scale(s))
        );
    });
}
