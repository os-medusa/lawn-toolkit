//! Input sequences from upstream tests/scroll_test.cpp, plus the thresholds
//! in ui/scroller.cpp that affect a pager and the device-time offset.
use lawn_toolkit::ui::{
    event::{CONTROL_MODIFIER, SHIFT_MODIFIER, ScrollEvent},
    geometry::PointF,
    scroller::{Axis, EventClock, Interruption, RESAMPLE_LATENCY, Scroller, Target},
};
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn scene(x: f64, y: f64) -> Scroller {
    Scroller::new(Target {
        position: p(x, y),
        horizontal: Axis::for_viewport(300., 2000., true),
        vertical: Axis::for_viewport(300., 2000., true),
    })
}
fn touch(s: &mut Scroller, x: f64, y: f64, t: f64) -> bool {
    s.handle_scroll(
        &ScrollEvent {
            delta_x: x,
            delta_y: y,
            precise: true,
            ..Default::default()
        },
        t,
        t,
    )
}
fn lift(s: &mut Scroller, t: f64) -> bool {
    s.handle_scroll(
        &ScrollEvent {
            precise: true,
            stop: true,
            ..Default::default()
        },
        t,
        t,
    )
}
fn frame(s: &mut Scroller, t: f64) {
    s.tick(t + RESAMPLE_LATENCY)
}
fn swipe(s: &mut Scroller, step: f64, start: f64) {
    for i in 1..=3 {
        touch(s, 0., step, start + 16. * f64::from(i));
    }
    lift(s, start + 50.);
}
#[test]
fn touchpad_scrolls_and_coasts_at_original_friction() {
    let mut s = scene(0., 500.);
    assert!(touch(&mut s, 0., 10., 1016.));
    assert_eq!(s.position().y, 500.);
    frame(&mut s, 1016.);
    assert_eq!(s.position().y, 510.);
    lift(&mut s, 1020.);
    swipe(&mut s, 16., 2000.);
    frame(&mut s, 2048.);
    assert_eq!(s.position().y, 558.);
    frame(&mut s, 2200.);
    let expected = 558. + 1000. * (1. - (-4.5_f64 * 0.152).exp()) / 4.5;
    assert!((s.position().y - expected).abs() < 1e-9);
    assert!(s.defer_hover());
    s.interrupt(Interruption::FingersDown, 2205.);
    let stopped = s.position();
    frame(&mut s, 2300.);
    assert_eq!(s.position(), stopped);
    assert!(!s.is_active());
}
#[test]
fn wheel_step_clamps_routes_modifiers_and_expires_after_120ms() {
    let mut s = scene(0., 500.);
    let mut e = ScrollEvent {
        value120_y: 120,
        delta_y: 10.,
        ..Default::default()
    };
    assert!(s.handle_scroll(&e, 1000., 1010.));
    assert_eq!(s.position(), p(0., 545.));
    assert!(!s.is_active() && s.is_scrolling());
    s.expire_wheel(1129.);
    assert!(s.is_scrolling());
    s.expire_wheel(1130.);
    assert!(!s.is_scrolling());
    e.modifiers = SHIFT_MODIFIER | CONTROL_MODIFIER;
    s.handle_scroll(&e, 1140., 1140.);
    assert_eq!(s.position(), p(300., 545.));
    s.view_moved(p(1700., 545.));
    assert!(!s.handle_scroll(&e, 1145., 1145.));
}
#[test]
fn stop_at_bounds_does_not_overshoot_unless_elastic() {
    let mut s = scene(0., 0.);
    s.set_elastic(false);
    swipe(&mut s, -10., 1000.);
    frame(&mut s, 1040.);
    assert_eq!(s.position().y, 0.);
    let mut t = scene(0., 0.);
    swipe(&mut t, -10., 2000.);
    frame(&mut t, 2040.);
    assert!(t.position().y < 0.);
    for stamp in (2056..=3000).step_by(16) {
        frame(&mut t, stamp as f64)
    }
    assert_eq!(t.position().y, 0.);
    assert!(!t.is_scrolling());
}
#[test]
fn interpolates_predicts_and_resumes_from_shown_position() {
    let mut s = scene(0., 500.);
    touch(&mut s, 0., 10., 1000.);
    touch(&mut s, 0., 10., 1010.);
    frame(&mut s, 1005.);
    assert_eq!(s.position(), p(0., 515.));
    frame(&mut s, 1030.);
    assert_eq!(s.position().y, 525.);
    touch(&mut s, 0., 10., 1080.);
    frame(&mut s, 1080.);
    assert_eq!(s.position().y, 535.);
    frame(&mut s, 1070.);
    assert_eq!(s.position().y, 535.);
    assert!(s.frame_requested());
    lift(&mut s, 1250.);
    frame(&mut s, 1400.);
    assert_eq!(s.position().y, 535.);
}
#[test]
fn rejected_axis_bubbles_and_input_cancellation_eats_until_stop() {
    let mut s = scene(0., 0.);
    s.set_axes(Axis::for_viewport(100., 400., true), Axis::default());
    assert!(!touch(&mut s, 0., 15., 1016.));
    s.interrupt(Interruption::ScrollBegan, 1019.);
    assert!(touch(&mut s, 8., 0., 1050.));
    frame(&mut s, 1050.);
    assert_eq!(s.position(), p(8., 0.));
    s.interrupt(Interruption::Input, 1055.);
    assert!(touch(&mut s, 9., 0., 1060.));
    assert!(!lift(&mut s, 1065.));
    assert!(touch(&mut s, 7., 0., 1070.));
    frame(&mut s, 1070.);
    assert_eq!(s.position().x, 15.);
}
#[test]
fn paged_waits_for_six_pixels_then_lands_on_a_whole_page() {
    let mut s = scene(0., 0.);
    s.set_paged(true);
    assert!(!touch(&mut s, 1., 2., 1000.));
    frame(&mut s, 1000.);
    assert_eq!(s.position(), p(0., 0.)); /* seed is held for interpolation, no request until threshold */
    assert!(touch(&mut s, 2., 6., 1016.));
    frame(&mut s, 1016.);
    assert_eq!(s.position(), p(0., 8.));
    touch(&mut s, 0., 12., 1032.);
    lift(&mut s, 1034.);
    frame(&mut s, 1100.);
    assert!(s.position().y > 20. && s.position().y < 300.);
    frame(&mut s, 2000.);
    assert_eq!(s.position(), p(0., 300.));
    assert!(!s.is_scrolling());
}
#[test]
fn paged_cancel_finishes_snap_and_wheel_is_left_to_the_view() {
    let mut s = scene(0., 0.);
    s.set_paged(true);
    swipe(&mut s, 16., 1000.);
    frame(&mut s, 1100.);
    assert!(s.is_active());
    s.cancel(true);
    assert_eq!(s.position().y, 300.);
    assert!(!s.handle_scroll(
        &ScrollEvent {
            value120_y: 120,
            ..Default::default()
        },
        1200.,
        1200.
    ));
    assert_eq!(s.position().y, 300.);
}
#[test]
fn device_timestamps_track_minimum_delay_and_wrap() {
    let mut c = EventClock::default();
    assert_eq!(c.map(1000, 1020.), 1020.);
    assert_eq!(c.map(1005, 1028.), 1025.);
    assert_eq!(c.map(1010, 1025.), 1025.);
    assert_eq!(c.map(3, 4000.), 4000.);
    assert_eq!(c.map(0, 4050.), 4050.);
}
#[test]
fn edge_crossing_and_spring_do_not_depend_on_frame_rate() {
    let run = |step: f64| {
        let mut s = scene(0., 1620.);
        swipe(&mut s, 16., 1000.);
        let mut time = 1048.;
        while time < 1150. {
            time = (time + step).min(1150.);
            frame(&mut s, time)
        }
        s.position().y
    };
    assert!((run(2.) - run(102.)).abs() < 1e-9);
}
#[test]
fn catching_a_snap_only_on_real_axis_movement() {
    let mut s = scene(0., 0.);
    s.set_paged(true);
    swipe(&mut s, 16., 1000.);
    frame(&mut s, 1100.);
    let first = s.position().y;
    // Resting fingers or an interruption alone cannot cancel a pager mid-snap.
    s.interrupt(Interruption::FingersDown, 1105.);
    frame(&mut s, 1130.);
    assert!(s.position().y > first);
    let before = s.position().y;
    assert!(!touch(&mut s, 0., 0., 1132.));
    assert!(touch(&mut s, 0., -12., 1148.));
    frame(&mut s, 1148.);
    assert!((s.position().y - (before - 12.)).abs() < 1e-9);
    lift(&mut s, 1400.);
    frame(&mut s, 2200.);
    assert_eq!(s.position().y, if before - 12. > 150. { 300. } else { 0. });
}
#[test]
fn pager_reverses_smoothly_after_pulling_past_an_end() {
    let mut s = scene(0., 0.);
    s.set_paged(true);
    swipe(&mut s, -12., 1000.);
    frame(&mut s, 1048.);
    let start = s.position().y;
    assert!(start < 0. && start > -75.);
    frame(&mut s, 1050.);
    assert!(
        s.position().y < start,
        "release must start at the outward velocity"
    );
    frame(&mut s, 1800.);
    assert_eq!(s.position().y, 0.);
}

#[test]
fn one_page_pager_can_follow_fingers_and_springs_back_to_zero() {
    let mut s = Scroller::new(Target {
        horizontal: Axis::for_pages(300., 1),
        ..Default::default()
    });
    s.set_paged(true);
    assert!(s.accepts_paging());
    assert_eq!(s.axes().0.maximum, 0.);
    assert!(touch(&mut s, 30., 0., 1000.));
    frame(&mut s, 1000.);
    let expected = 75. * 30. / 105.;
    assert!((s.position().x - expected).abs() < 1e-9);
    assert!((s.page_progress().x - expected / 300.).abs() < 1e-9);
    lift(&mut s, 1100.);
    frame(&mut s, 1800.);
    assert_eq!(s.position(), p(0., 0.));
    frame(&mut s, 2000.);
    assert!(!s.frame_requested());
}

#[test]
fn cancelled_pointer_stream_does_not_flick_and_next_gesture_is_fresh() {
    let mut s = scene(0., 0.);
    s.set_paged(true);
    s.begin_input();
    for (i, time) in [1000., 1010., 1020.].into_iter().enumerate() {
        assert!(touch(&mut s, 15.25, 1., time));
        frame(&mut s, time);
        assert!((s.page_progress().x - (i + 1) as f64 * 15.25 / 300.).abs() < 1e-9);
    }
    // A real lift would flick to page 1; cancellation settles the nearest
    // displayed page without ever using that high release velocity.
    s.cancel_input(true);
    assert_eq!(s.position(), p(0., 0.));
    assert!(!s.is_active());
    assert!(!s.frame_requested());
    frame(&mut s, 2000.);
    assert!(!s.frame_requested());
    s.begin_input();
    assert!(touch(&mut s, 19.5, 0., 2020.));
    frame(&mut s, 2020.);
    assert_eq!(s.position(), p(19.5, 0.));
}

#[test]
fn geometry_change_retires_old_page_animation_and_keeps_page_number() {
    let mut s = Scroller::new(Target {
        horizontal: Axis::for_pages(300., 4),
        ..Default::default()
    });
    s.set_paged(true);
    touch(&mut s, 12., 0., 1000.);
    touch(&mut s, 12., 0., 1010.);
    lift(&mut s, 1011.);
    frame(&mut s, 1030.);
    assert!(s.is_active());
    s.set_axes(Axis::for_pages(200., 4), Axis::default());
    assert_eq!(s.position(), p(200., 0.));
    assert_eq!(s.page_progress(), p(1., 0.));
    assert!(!s.is_active() && !s.frame_requested());
    frame(&mut s, 2200.);
    assert_eq!(s.position(), p(200., 0.));
    assert!(!s.frame_requested());
    s.set_axes(Axis::for_pages(200., 1), Axis::default());
    assert_eq!(s.position(), p(0., 0.));
}

#[test]
fn regression_shifted_wheel_keeps_pre_redirected_horizontal_input() {
    let mut s = scene(0., 500.);
    let e = ScrollEvent {
        value120_x: 120,
        modifiers: SHIFT_MODIFIER,
        ..Default::default()
    };
    assert!(s.handle_scroll(&e, 1000., 1000.));
    assert_eq!(s.position(), p(45., 500.));
}
