// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, Context, MouseButton, TestApp, Window, WindowBounds, WindowOptions, canvas, div, point,
    prelude::*, px, size,
};
use lawn_toolkit::ui::{
    animation::Animation,
    bubble_shape::{BubbleShape, Edge},
    geometry::{Color, PointF, Rect, RectF, SizeF},
    layout::{BoxLayout, Cell, LayoutHints},
    rounded_shape::RoundedShapeSpec,
    smooth_rectangle::draw_smooth_rounded_rectangle,
};
use std::{cell::Cell as Count, rc::Rc, time::Duration};
struct TestShape {
    clock: Animation,
    last: f64,
    painted: Rc<Count<usize>>,
}
impl Render for TestShape {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(value) = self.clock.frame(w, cx) {
            self.last = value;
        }
        let out = self.painted.clone();
        canvas(
            |_, _, _| (),
            move |b, _, w, _| {
                let bubble = BubbleShape {
                    width: 124.,
                    height: 48.,
                    radius: 8.,
                    arrow_edge: Edge::Bottom,
                    arrow_position: 45.,
                    ..Default::default()
                };
                let p = PointF {
                    x: b.origin.x.into(),
                    y: b.origin.y.into(),
                };
                let path = bubble.path();
                w.paint_path(path.gpui_fill(p).unwrap(), gpui::rgb(0x334455));
                w.paint_path(
                    path.gpui_stroke(
                        p,
                        gpui::StrokeOptions {
                            line_width: 2.,
                            ..Default::default()
                        },
                    )
                    .unwrap(),
                    gpui::rgb(0x111111),
                );
                let r = RectF {
                    x: p.x + 2.,
                    y: p.y + 50.,
                    width: 50.,
                    height: 20.,
                };
                draw_smooth_rounded_rectangle(
                    w,
                    r,
                    8.,
                    Color::rgb(0xddaaaa),
                    1.,
                    Color::rgb(0xaaaaaa),
                    1.,
                );
                RoundedShapeSpec {
                    quad: Rect {
                        x: 5,
                        y: 6,
                        width: 40,
                        height: 25,
                    },
                    radius: 6.,
                    inset: 1.,
                    border_width: 2.,
                    continuous: true,
                    fill: Color::rgb(0xaa2233),
                    border: Color::rgb(0),
                }
                .paint(w)
                .unwrap();
                out.set(out.get() + 1);
            },
        )
        .size_full()
    }
}
#[test]
fn animation_requests_next_platform_frame_and_paints_native_curves() {
    let mut app = TestApp::new();
    let n = Rc::new(Count::new(0));
    let painted = n.clone();
    let mut win = app.open_window(|_, _| {
        let mut clock = Animation::new();
        clock.duration = Duration::from_millis(100);
        clock.start();
        TestShape {
            clock,
            last: -1.,
            painted,
        }
    });
    win.draw();
    assert_eq!(win.read(|v, _| v.last), 0.);
    assert!(n.get() > 0);
    for _ in 0..7 {
        app.update(|cx| {
            cx.background_executor()
                .advance_clock(Duration::from_millis(16))
        });
        win.update(|_, w, cx| {
            w.simulate_next_frame(cx);
        });
        win.draw();
    }
    assert_eq!(win.read(|v, _| v.last), 1.);
    assert!(!win.read(|v, _| v.clock.is_running()));
}
#[test]
fn box_layout_hosts_native_child_at_the_computed_coordinates() {
    let mut app = TestApp::new();
    let seen = Rc::new(Count::new(0));
    let n = seen.clone();
    let mut win = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(200.), px(50.)),
            ))),
            ..Default::default()
        },
        move |_, _| {
            let mut layout = BoxLayout::row();
            layout.spacing = 8.;
            layout.add(Cell::item(
                SizeF {
                    width: 20.,
                    height: 10.,
                },
                LayoutHints::default(),
            ));
            layout.add(
                Cell::item(
                    SizeF {
                        width: 40.,
                        height: 20.,
                    },
                    LayoutHints::default(),
                )
                .with_view(move |_, _| {
                    let n = n.clone();
                    div()
                        .size_full()
                        .id("target")
                        .on_click(move |_, _, _| n.set(n.get() + 1))
                }),
            );
            layout
        },
    );
    win.draw();
    for x in [25., 30., 80.] {
        let at = point(px(x), px(20.));
        win.simulate_mouse_move(at);
        win.draw();
        win.simulate_click(at, MouseButton::Left);
    }
    assert_eq!(seen.get(), 1);
}
