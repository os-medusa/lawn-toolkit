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
fn finger(w: &mut TestAppWindow<Host>, y: f32, phase: TouchPhase) {
    send(
        w,
        ScrollDelta::Pixels(point(px(0.), px(y))),
        phase,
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
        ScrollDelta::Lines(point(0., -3.)),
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
    finger(&mut w, 50., TouchPhase::Started);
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
    for step in 0..3 {
        a.advance_clock(Duration::from_millis(16));
        send(
            &mut w,
            ScrollDelta::Pixels(point(px(0.), px(-12.))),
            if step == 0 {
                TouchPhase::Started
            } else {
                TouchPhase::Moved
            },
            ScrollSource::Pointer,
        );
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
    for i in 0..3 {
        a.advance_clock(Duration::from_millis(16));
        finger(
            &mut w,
            -10.,
            if i == 0 {
                TouchPhase::Started
            } else {
                TouchPhase::Moved
            },
        );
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
    w.simulate_event(ScrollEvent {
        position: point(px(30.), px(30.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-10.))),
        touch_phase: TouchPhase::Started,
        source: ScrollSource::Pointer,
        modifiers: Default::default(),
    });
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
    for i in 0..3 {
        a.advance_clock(Duration::from_millis(16));
        finger(
            &mut w,
            -10.,
            if i == 0 {
                TouchPhase::Started
            } else {
                TouchPhase::Moved
            },
        );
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

// A real consumer of the public common ScrollView API, not a second pager
// implementation or a test that directly sets model state.
struct Pager {
    scroll: ScrollView,
    pages: usize,
    visible: bool,
    origin: Rc<Cell<f32>>,
}
impl Render for Pager {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let origin = self.origin.clone();
        div().size_full().when(self.visible, |el| {
            el.child(
                self.scroll.element(
                    "pager",
                    div().w(px(200. * self.pages as f32)).h_full().child(
                        canvas(
                            move |b, _, _| origin.set(b.origin.x.into()),
                            |_, _, _, _| (),
                        )
                        .size_full(),
                    ),
                ),
            )
        })
    }
}
fn pager(a: &mut TestApp, pages: usize) -> TestAppWindow<Pager> {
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
            let mut scroll = ScrollView::new();
            scroll.set_scroll_directions(true, false);
            scroll.set_paged(true);
            scroll.set_horizontal_bar_policy(ui::scroll_view::BarPolicy::AlwaysOff);
            Pager {
                scroll,
                pages,
                visible: true,
                origin: Default::default(),
            }
        },
    );
    w.draw();
    w
}
fn pointer_scroll<V: Render>(w: &mut TestAppWindow<V>, x: f32, y: f32, phase: TouchPhase) {
    w.simulate_event(ScrollEvent {
        position: point(px(30.), px(30.)),
        delta: ScrollDelta::Pixels(point(px(x), px(y))),
        touch_phase: phase,
        source: ScrollSource::Pointer,
        modifiers: Default::default(),
    });
    w.draw();
}
fn pager_frame(w: &mut TestAppWindow<Pager>) -> usize {
    let callbacks = w.update(|_, window, cx| window.simulate_next_frame(cx));
    w.draw();
    callbacks
}
#[test]
fn native_horizontal_pager_follows_fractional_fingers_then_snaps_and_idles() {
    let mut a = TestApp::new();
    let mut w = pager(&mut a, 3);
    pointer_scroll(&mut w, -3.25, 0., TouchPhase::Started);
    assert_eq!(w.read(|v, _| v.scroll.page_progress().x), 0.);
    a.advance_clock(Duration::from_millis(16));
    pointer_scroll(&mut w, -7.125, 0., TouchPhase::Moved);
    a.advance_clock(Duration::from_millis(5));
    pager_frame(&mut w);
    assert!((w.read(|v, _| v.scroll.page_progress().x) - 10.375 / 200.).abs() < 1e-9);
    assert!(w.read(|v, _| v.scroll.moving()));
    let scale = w.update(|_, window, _| window.scale_factor());
    assert_eq!(
        w.read(|v, _| v.origin.get()),
        (-10.375 * scale).round() / scale
    );
    a.advance_clock(Duration::from_millis(16));
    pointer_scroll(&mut w, -110., 2., TouchPhase::Moved);
    a.advance_clock(Duration::from_millis(100));
    pager_frame(&mut w);
    pointer_scroll(&mut w, 0., 0., TouchPhase::Ended);
    a.advance_clock(Duration::from_millis(600));
    pager_frame(&mut w);
    assert_eq!(w.read(|v, _| v.scroll.page_progress().x), 1.);
    assert!(!w.read(|v, _| v.scroll.moving()));
    // There can be a final invalidation for the frame that reached its
    // destination. After draining it there is no periodic motion callback.
    a.advance_clock(Duration::from_millis(16));
    pager_frame(&mut w);
    a.advance_clock(Duration::from_secs(30));
    assert_eq!(pager_frame(&mut w), 0);
}
#[test]
fn native_cancelled_pointer_is_not_a_flick_and_hidden_pager_drops_old_stream() {
    let mut a = TestApp::new();
    let mut w = pager(&mut a, 3);
    pointer_scroll(&mut w, -12., 0., TouchPhase::Started);
    a.advance_clock(Duration::from_millis(10));
    pointer_scroll(&mut w, -12., 0., TouchPhase::Moved);
    a.advance_clock(Duration::from_millis(5));
    pager_frame(&mut w);
    assert!(w.read(|v, _| v.scroll.moving()));
    pointer_scroll(&mut w, 0., 0., TouchPhase::Cancelled);
    assert_eq!(w.read(|v, _| v.scroll.page_progress().x), 0.);
    assert!(!w.read(|v, _| v.scroll.moving()));
    pointer_scroll(&mut w, -12., 0., TouchPhase::Started);
    w.update(|v, _, cx| {
        v.visible = false;
        cx.notify();
    });
    w.draw();
    a.advance_clock(Duration::from_millis(50));
    w.update(|v, _, cx| {
        v.visible = true;
        cx.notify();
    });
    w.draw();
    assert!(!w.read(|v, _| v.scroll.moving()));
    assert_eq!(w.read(|v, _| v.scroll.page_progress().x), 0.);
    pointer_scroll(&mut w, -14., 0., TouchPhase::Started);
    assert!((w.read(|v, _| v.scroll.page_progress().x) - 14. / 200.).abs() < 1e-9);
}
#[test]
fn native_one_page_pager_reserves_subthreshold_and_rubber_bands() {
    let mut a = TestApp::new();
    let mut w = pager(&mut a, 1);
    pointer_scroll(&mut w, -3., 0., TouchPhase::Started);
    a.advance_clock(Duration::from_millis(16));
    pointer_scroll(&mut w, -27., 0., TouchPhase::Moved);
    a.advance_clock(Duration::from_millis(5));
    pager_frame(&mut w);
    let expected = 50. * 30. / 80.;
    assert!((w.read(|v, _| v.scroll.scroll_position().x) - expected).abs() < 1e-9);
    assert_eq!(w.read(|v, _| v.scroll.scroll_handle().offset().x), px(0.));
    pointer_scroll(&mut w, 0., 0., TouchPhase::Ended);
    a.advance_clock(Duration::from_millis(600));
    pager_frame(&mut w);
    assert_eq!(w.read(|v, _| v.scroll.page_progress().x), 0.);
}
#[test]
fn nested_pager_does_not_dual_scroll_its_parent_during_axis_threshold() {
    let mut a = TestApp::new();
    let mut w = two(&mut a, true);
    w.update(|v, _, cx| {
        v.right.set_paged(true);
        cx.notify();
    });
    w.draw();
    pointer_scroll(&mut w, -3., -2., TouchPhase::Started);
    a.advance_clock(Duration::from_millis(16));
    pointer_scroll(&mut w, -8., -1., TouchPhase::Moved);
    a.advance_clock(Duration::from_millis(5));
    w.update(|_, window, cx| window.simulate_next_frame(cx));
    w.draw();
    let (outer, inner) = w.read(|v, _| (v.left.scroll_position().y, v.right.scroll_position().x));
    assert_eq!(outer, 0.);
    assert!((inner - 11.).abs() < 1e-9, "{inner}");
}

#[test]
fn unphased_continuous_input_cannot_strand_a_native_pager() {
    let mut a = TestApp::new();
    let mut w = pager(&mut a, 3);
    pointer_scroll(&mut w, -120., 0., TouchPhase::Moved);
    assert_eq!(w.read(|v, _| v.scroll.page_progress().x), 0.);
    assert!(!w.read(|v, _| v.scroll.moving()));
}

#[test]
fn regression_wayland_lines_are_already_line_units() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app);
    // The stock Linux Wayland backend emits Lines(-3) for one physical
    // value120 notch. The Toolkit line height is 15 logical pixels.
    send(
        &mut w,
        ScrollDelta::Lines(point(0., -3.)),
        TouchPhase::Moved,
        ScrollSource::Pointer,
    );
    assert_eq!(pos(&w), 45.);
    send(
        &mut w,
        ScrollDelta::Lines(point(0., -0.5)),
        TouchPhase::Moved,
        ScrollSource::Pointer,
    );
    assert_eq!(pos(&w), 52.5);
    send(
        &mut w,
        ScrollDelta::Lines(point(0., -0.01)),
        TouchPhase::Moved,
        ScrollSource::Pointer,
    );
    assert!((pos(&w) - 52.65).abs() < 1e-5);
    let raw = lawn_toolkit::ui::event::native::scroll(
        &ScrollEvent {
            position: point(px(30.), px(30.)),
            delta: ScrollDelta::Lines(point(0., -3.)),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
            modifiers: Default::default(),
        },
        15.,
        lawn_toolkit::ui::geometry::SizeF {
            width: 200.,
            height: 100.,
        },
    );
    assert_eq!((raw.delta_y, raw.value120_y), (45., 120));
}

#[test]
fn regression_wayland_shifted_wheel_keeps_already_horizontal_delta() {
    let mut app = TestApp::new();
    let mut w = two(&mut app, true);
    w.simulate_event(ScrollEvent {
        position: point(px(30.), px(30.)),
        delta: ScrollDelta::Lines(point(-3., 0.)),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
        modifiers: gpui::Modifiers {
            shift: true,
            ..Default::default()
        },
    });
    w.draw();
    assert_eq!(
        w.read(|v, _| (v.left.scroll_position().y, v.right.scroll_position().x)),
        (0., 45.)
    );
}

#[test]
fn regression_unphased_pointer_stream_does_not_pin_first_viewport() {
    let mut app = TestApp::new();
    let mut w = two(&mut app, false);
    // Exactly the Moved-only sequence produced by stock Wayland continuous input.
    w.simulate_scroll(point(px(30.), px(30.)), point(px(0.), px(-10.)));
    w.draw();
    app.advance_clock(Duration::from_millis(1000));
    w.simulate_scroll(point(px(150.), px(30.)), point(px(0.), px(-10.)));
    w.draw();
    app.advance_clock(Duration::from_millis(200));
    w.draw();
    assert_eq!(
        w.read(|v, _| (v.left.scroll_position().y, v.right.scroll_position().y)),
        (10., 10.)
    );
    assert!(w.read(|v, _| !v.left.moving() && !v.right.moving()));
}

#[test]
fn regression_unphased_pointer_never_strands_elastic_overshoot() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app);
    send(
        &mut w,
        ScrollDelta::Pixels(point(px(0.), px(50.))),
        TouchPhase::Moved,
        ScrollSource::Pointer,
    );
    app.advance_clock(Duration::from_secs(1));
    next(&mut w);
    assert_eq!(pos(&w), 0.);
    assert!(!w.read(|v, _| v.scroll.moving()));
}

#[test]
fn phased_zero_start_can_claim_later_and_ended_releases_the_owner() {
    let mut app = TestApp::new();
    let mut w = two(&mut app, false);
    let send = |w: &mut TestAppWindow<Two>, x, y, phase| {
        w.simulate_event(ScrollEvent {
            position: point(px(x), px(30.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            touch_phase: phase,
            source: ScrollSource::Pointer,
            modifiers: Default::default(),
        });
        w.draw();
    };
    send(&mut w, 30., 0., TouchPhase::Started);
    app.advance_clock(Duration::from_millis(16));
    send(&mut w, 30., -8., TouchPhase::Moved);
    app.advance_clock(Duration::from_millis(16));
    send(&mut w, 150., -8., TouchPhase::Moved);
    app.advance_clock(Duration::from_millis(5));
    w.draw();
    assert!(w.read(|v, _| v.left.scroll_position().y >= 8.));
    assert_eq!(w.read(|v, _| v.right.scroll_position().y), 0.);
    send(&mut w, 150., 0., TouchPhase::Ended);
    app.advance_clock(Duration::from_secs(1));
    w.update(|_, window, cx| window.simulate_next_frame(cx));
    w.draw();
    send(&mut w, 150., -7., TouchPhase::Moved);
    assert_eq!(w.read(|v, _| v.right.scroll_position().y), 7.);
}
