// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{TestApp, Window, canvas, prelude::*};
use lawn_toolkit::ui::{
    geometry::{Color, PointF, RectF},
    painter::{Corners, Painter},
};
struct Shadow(std::rc::Rc<std::cell::Cell<bool>>);
impl Render for Shadow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let painted = self.0.clone();
        canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                let mut p = Painter::new(w);
                p.clip(RectF {
                    x: 0.,
                    y: 0.,
                    width: 100.,
                    height: 100.,
                })
                .unwrap();
                let shape = RectF {
                    x: 30.,
                    y: 30.,
                    width: 40.,
                    height: 40.,
                };
                p.draw_outer_shadow(
                    shape,
                    0.,
                    Corners::Circular,
                    5.,
                    Color::rgb(0),
                    PointF { x: 2., y: 3. },
                )
                .unwrap();
                assert!(
                    p.draw_outer_shadow(
                        shape,
                        5.,
                        Corners::Continuous,
                        5.,
                        Color::rgb(0),
                        PointF::default()
                    )
                    .is_err()
                );
                painted.set(true);
            },
        )
        .size_full()
    }
}
#[test]
fn native_paint_calls_accept_a_square_outer_shadow_and_reject_inverse_curved_coverage() {
    let mut a = TestApp::new();
    let done = std::rc::Rc::new(std::cell::Cell::new(false));
    let d = done.clone();
    let mut w = a.open_window(move |_, _| Shadow(d));
    w.draw();
    assert!(done.get());
}
