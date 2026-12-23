// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, MouseButton, ScrollDelta, ScrollEvent, ScrollSource, TestApp, TestAppWindow,
    TouchPhase, Window, WindowBounds, WindowOptions, canvas, div, point, prelude::*, px, size,
};
use lawn_toolkit::ui::{self, geometry::PointF, scroll_view::ScrollView};
use std::{cell::Cell, rc::Rc, time::Duration};
struct Host {
    scroll: ScrollView,
    top: Rc<Cell<f32>>,
    clicked: Rc<Cell<bool>>,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let top = self.top.clone();
        let clicked = self.clicked.clone();
        self.scroll.element(
            "scroll",
            div().w_full().h(px(1000.)).child(
                div()
                    .id("first-row")
                    .h(px(16.))
                    .w_full()
                    .on_mouse_down(MouseButton::Left, move |_, _, _| clicked.set(true))
                    .child(
                        canvas(move |b, _, _| top.set(b.origin.y.into()), |_, _, _, _| ())
                            .size_full(),
                    ),
            ),
        )
    }
}
fn fixture(a: &mut TestApp) -> TestAppWindow<Host> {
    a.update(ui::init);
    let mut w = a.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(200.), px(100.)),
            ))),
            ..Default::default()
        },
        |_, _| Host {
            scroll: ScrollView::new(),
            top: Default::default(),
            clicked: Default::default(),
        },
    );
    w.draw();
    w
}
fn send(w: &mut TestAppWindow<Host>, delta: ScrollDelta, phase: TouchPhase, source: ScrollSource) {
    w.simulate_event(ScrollEvent {
        position: point(px(30.), px(30.)),
        delta,
        touch_phase: phase,
        source,
        modifiers: Default::default(),
    });
    w.draw();
}
fn finger(w: &mut TestAppWindow<Host>, y: f32) {
    send(
        w,
        ScrollDelta::Pixels(point(px(0.), px(y))),
        TouchPhase::Moved,
        ScrollSource::Pointer,
    )
}
fn lift(w: &mut TestAppWindow<Host>) {
    send(
        w,
        ScrollDelta::Pixels(point(px(0.), px(0.))),
        TouchPhase::Ended,
        ScrollSource::Pointer,
    )
}
fn next(w: &mut TestAppWindow<Host>) {
    w.update(|_, window, cx| {
        window.simulate_next_frame(cx);
    });
    w.draw();
}
fn pos(w: &TestAppWindow<Host>) -> f64 {
    w.read(|v, _| v.scroll.scroll_position().y)
}
#[test]
fn native_wheel_is_45_pixels_once_and_touch_momentum_is_not_multiplied() {
    let mut a = TestApp::new();
    let mut w = fixture(&mut a);
    send(
        &mut w,
        ScrollDelta::Lines(point(0., -1.)),
        TouchPhase::Moved,
        ScrollSource::Pointer,
    );
    assert_eq!(pos(&w), 45.);
    assert_eq!(w.read(|v, _| v.scroll.scroll_handle().offset().y), px(-45.));
    send(
        &mut w,
        ScrollDelta::Pixels(point(px(0.), px(-12.))),
        TouchPhase::Moved,
        ScrollSource::Touch,
    );
    assert_eq!(pos(&w), 57.);
    a.advance_clock(Duration::from_millis(250));
    w.draw();
    assert_eq!(pos(&w), 57.);
}
#[test]
fn native_rubber_band_moves_content_and_hitboxes_without_mutating_scroll_extents() {
    let mut a = TestApp::new();
    let mut w = fixture(&mut a);
    finger(&mut w, 50.);
    let expected = -50_f64 * 0.55 / (1. + 50. * 0.55 / 100.);
    assert!(
        (pos(&w) - expected).abs() < 1e-8,
        "{} vs {}",
        pos(&w),
        expected
    );
    let scale = w.update(|_, w, _| w.scale_factor());
    let shown = (-expected as f32 * scale).round() / scale;
    assert_eq!(w.read(|v, _| v.top.get()), shown);
    assert_eq!(
        w.read(|v, _| v.scroll.scroll_handle().max_offset().y),
        px(900.)
    );
    assert_eq!(w.read(|v, _| v.scroll.scroll_handle().offset().y), px(0.));
    w.simulate_click(point(px(10.), px(shown + 3.)), MouseButton::Left);
    assert!(w.read(|v, _| v.clicked.get()));
    w.draw();
    assert_eq!(pos(&w), 0.);
}
#[test]
fn native_pager_releases_to_a_viewport_page() {
    let mut a = TestApp::new();
    let mut w = fixture(&mut a);
    w.update(|v, _, _| v.scroll.set_paged(true));
    for _ in 0..3 {
        a.advance_clock(Duration::from_millis(16));
        finger(&mut w, -12.);
    }
    a.advance_clock(Duration::from_millis(4));
    lift(&mut w);
    assert!(w.read(|v, _| v.scroll.moving()));
    a.advance_clock(Duration::from_millis(600));
    next(&mut w);
    assert_eq!(pos(&w), 100.);
    assert!(!w.read(|v, _| v.scroll.moving()));
}
#[test]
fn external_handle_and_programmatic_jump_cancel_the_coast() {
    let mut a = TestApp::new();
    let mut w = fixture(&mut a);
    for _ in 0..3 {
        a.advance_clock(Duration::from_millis(16));
        finger(&mut w, -10.);
    }
    lift(&mut w);
    a.advance_clock(Duration::from_millis(62));
    next(&mut w);
    assert!(pos(&w) > 30.);
    w.update(|v, _, cx| {
        v.scroll
            .scroll_handle()
            .set_offset(point(px(0.), px(-155.)));
        cx.notify();
    });
    w.draw();
    assert_eq!(pos(&w), 155.);
    assert!(!w.read(|v, _| v.scroll.moving()));
    w.update(|v, _, cx| {
        v.scroll.set_scroll_position(PointF { x: 0., y: 60.25 });
        cx.notify();
    });
    w.draw();
    assert_eq!(pos(&w), 60.25);
    let scale = w.update(|_, w, _| w.scale_factor());
    assert_eq!(w.read(|v, _| v.top.get()), -(60.25 * scale).round() / scale);
}
struct Two {
    left: ScrollView,
    right: ScrollView,
    nested: bool,
}
impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.nested {
            div().size_full().child(
                self.left.element(
                    "outer",
                    div().w_full().h(px(1000.)).child(
                        div()
                            .w_full()
                            .h(px(80.))
                            .child(self.right.element("inner", div().w(px(900.)).h(px(80.)))),
                    ),
                ),
            )
        } else {
            div()
                .size_full()
                .flex()
                .flex_row()
                .child(
                    div()
                        .w(px(100.))
                        .h_full()
                        .child(self.left.element("left", div().h(px(1000.)))),
                )
                .child(
                    div()
                        .w(px(100.))
                        .h_full()
                        .child(self.right.element("right", div().h(px(1000.)))),
                )
        }
    }
}
fn two(a: &mut TestApp, nested: bool) -> TestAppWindow<Two> {
    a.update(ui::init);
    let mut w = a.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(200.), px(100.)),
            ))),
            ..Default::default()
        },
        move |_, _| {
            let mut right = ScrollView::new();
            if nested {
                right.set_scroll_directions(true, false)
            }
            Two {
                left: ScrollView::new(),
                right,
                nested,
            }
        },
    );
    w.draw();
    w
}
#[test]
fn native_gesture_keeps_its_first_view_after_pointer_crosses_into_sibling() {
    let mut a = TestApp::new();
    let mut w = two(&mut a, false);
    w.simulate_scroll(point(px(30.), px(30.)), point(px(0.), px(-10.)));
    w.draw();
    a.advance_clock(Duration::from_millis(16));
    w.simulate_scroll(point(px(150.), px(30.)), point(px(0.), px(-10.)));
    a.advance_clock(Duration::from_millis(5));
    w.draw();
    assert_eq!(
        w.read(|v, _| (v.left.scroll_position().y, v.right.scroll_position().y)),
        (20., 0.)
    );
}
#[test]
fn a_rejected_axis_reaches_its_native_parent_only_once() {
    let mut a = TestApp::new();
    let mut w = two(&mut a, true);
    w.simulate_scroll(point(px(30.), px(30.)), point(px(0.), px(-12.)));
    w.draw();
    assert_eq!(
        w.read(|v, _| (v.left.scroll_position().y, v.right.scroll_position().x)),
        (12., 0.)
    );
}

#[test]
fn keyboard_press_stops_a_coast_in_its_native_window() {
    let mut a = TestApp::new();
    let mut w = fixture(&mut a);
    for _ in 0..3 {
        a.advance_clock(Duration::from_millis(16));
        finger(&mut w, -10.);
    }
    lift(&mut w);
    a.advance_clock(Duration::from_millis(60));
    next(&mut w);
    assert!(w.read(|v, _| v.scroll.moving()));
    let stopped = pos(&w);
    w.simulate_keystroke("a");
    a.advance_clock(Duration::from_millis(80));
    next(&mut w);
    assert_eq!(pos(&w), stopped);
    assert!(!w.read(|v, _| v.scroll.moving()));
}
