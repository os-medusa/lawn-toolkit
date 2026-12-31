//! Slider cases include Cutefish's controls_test.cpp test vectors.
use lawn_toolkit::ui::{
    geometry::{PointF, RectF, SizeF},
    progress::ProgressModel,
    slider::{Slider, SnapMode},
};
use std::{cell::RefCell, rc::Rc};

fn size(width: f64, height: f64) -> SizeF {
    SizeF { width, height }
}
fn at(x: f64) -> PointF {
    PointF { x, y: 13. }
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} != {b}");
}

#[test]
fn slider_snaps_and_keys_follow_upstream_controls_test() {
    let mut s = Slider::new();
    s.set_range(0., 10.);
    s.set_step_size(1.);
    let changes = Rc::new(RefCell::new(vec![]));
    s.on_moved = Some(Box::new({
        let changes = changes.clone();
        move |v| changes.borrow_mut().push(v)
    }));
    let bounds = size(222., 27.);
    s.pointer_press(at(11. + 200. * 0.36), bounds);
    s.pointer_release();
    assert_eq!(s.value(), 4.);
    assert!(s.key_press("right"));
    assert_eq!(s.value(), 5.);
    assert!(s.key_press("end"));
    assert_eq!(s.value(), 10.);
    assert!(!s.key_press("space"));
    s.set_value(9.5);
    assert_eq!(s.value(), 9.5);
    s.set_range(0., 3.);
    assert_eq!(s.value(), 3.);
    assert_eq!(*changes.borrow(), [4., 5., 10.]); // no callback on programmatic changes
}

#[test]
fn slider_follows_pointer_between_steps_then_lands_on_release() {
    let mut s = Slider::new();
    s.set_range(0., 10.);
    s.set_step_size(1.);
    assert_eq!(s.size_hint(), size(200., 27.));
    let presses = Rc::new(RefCell::new(vec![]));
    s.on_pressed_changed = Some(Box::new({
        let presses = presses.clone();
        move |v| presses.borrow_mut().push(v)
    }));
    let bounds = size(222., 27.);
    s.pointer_press(at(11. + 200. * 0.36), bounds);
    close(s.visual_position(), 0.36);
    assert_eq!(s.value(), 4.);
    assert!(s.is_pressed());
    s.pointer_move(at(11. + 200. * 0.53), bounds);
    close(s.visual_position(), 0.53);
    assert_eq!(s.value(), 5.);
    s.pointer_release();
    close(s.visual_position(), 0.5);
    assert!(!s.is_pressed());
    assert_eq!(*presses.borrow(), [true, false]);
    s.set_stepped(true);
    assert_eq!(s.size_hint(), size(200., 32.));
    s.pointer_press(at(11. + 200. * 0.36), bounds);
    close(s.visual_position(), 0.4);
}

#[test]
fn grabbing_handle_keeps_offset_and_drag_clamps_outside() {
    let mut s = Slider::new();
    s.set_value(0.5);
    let bounds = size(222., 27.);
    s.pointer_press(at(115.), bounds);
    assert_eq!(s.value(), 0.5);
    s.pointer_move(at(165.), bounds);
    assert_eq!(s.value(), 0.75);
    s.pointer_move(at(-1000.), bounds);
    assert_eq!(s.value(), 0.);
    s.pointer_move(at(1000.), bounds);
    assert_eq!(s.value(), 1.);
    s.pointer_release();
    s.pointer_move(at(-100.), bounds);
    assert_eq!(s.value(), 1.);
}

#[test]
fn stepped_no_snap_still_quantizes_the_value_like_upstream() {
    let mut s = Slider::new();
    s.set_range(0., 10.);
    s.set_step_size(2.);
    s.set_stepped(true);
    s.set_snap_mode(SnapMode::NoSnap);
    let bounds = size(222., 32.);
    s.pointer_press(at(11. + 200. * 0.53), bounds);
    assert_eq!(s.value(), 6.);
    close(s.visual_position(), 0.53);
    s.pointer_release();
    close(s.visual_position(), 0.6);
}

#[test]
fn reversed_zero_and_narrow_ranges() {
    let mut s = Slider::new();
    s.set_range(10., 0.);
    s.set_value(7.5);
    s.set_step_size(2.);
    assert!(s.key_press("right"));
    assert_eq!(s.value(), 5.5);
    assert!(s.key_press("left"));
    assert_eq!(s.value(), 7.5);
    s.key_press("home");
    assert_eq!(s.value(), 10.);
    let bounds = size(222., 27.);
    s.pointer_press(at(11. + 200. * 0.5), bounds);
    assert_eq!(s.value(), 4.); // round(-2.5) -> -3, anchored at 'from'
    s.pointer_release();
    s.set_range(3., 3.);
    assert_eq!(s.visual_position(), 0.);
    s.pointer_press(at(70.), size(22., 27.));
    assert_eq!(s.value(), 3.);
    s.pointer_release();
    assert_eq!(s.visual_position(), 0.);
}

#[test]
fn disabled_and_continuous_key_behavior() {
    let mut s = Slider::new();
    s.set_step_size(-1.);
    assert!(s.key_press("up"));
    close(s.value(), 0.1);
    s.set_enabled(false);
    assert!(!s.key_press("up"));
    s.pointer_press(at(170.), size(200., 27.));
    assert!(!s.is_pressed());
    close(s.value(), 0.1);
    let r = RectF {
        x: 0.,
        y: 0.,
        width: 200.,
        height: 27.,
    };
    assert_eq!(
        s.visual_rect(r),
        RectF {
            x: -15.,
            y: -11.,
            width: 230.,
            height: 57.
        }
    );
}

#[test]
fn progress_clamps_and_never_draws_a_fill_smaller_than_a_dot() {
    let mut p = ProgressModel::new();
    let sz = p.size_hint();
    assert_eq!(sz, size(200., 6.));
    assert_eq!(p.fill_rect(sz, 0.), None);
    p.set_value(0.001);
    assert_eq!(
        p.fill_rect(sz, 0.),
        Some(RectF {
            x: 0.,
            y: 0.,
            width: 6.,
            height: 6.
        })
    );
    p.set_value(1.5);
    assert_eq!(p.value(), 1.);
    assert_eq!(p.fill_rect(sz, 0.).unwrap().width, 200.);
    p.set_value(-0.5);
    assert_eq!(p.value(), 0.);
    assert_eq!(p.fill_rect(sz, 0.), None);
}

#[test]
fn indeterminate_progress_covers_a_third_and_retains_the_value() {
    let mut p = ProgressModel::new();
    p.set_value(0.75);
    p.set_indeterminate(true);
    let sz = size(120., 6.);
    for (phase, x) in [(0., 0.), (0.5, 40.), (1., 80.)] {
        assert_eq!(
            p.fill_rect(sz, phase),
            Some(RectF {
                x,
                y: 0.,
                width: 40.,
                height: 6.
            })
        );
    }
    p.set_indeterminate(false);
    assert_eq!(p.fill_rect(sz, 0.).unwrap().width, 90.);
}

#[test]
fn busy_indicator_turns_restarts_and_stops_when_hidden() {
    use lawn_toolkit::ui::progress::BusyIndicator;
    use std::time::Duration;
    let mut busy = BusyIndicator::new();
    assert_eq!(busy.size_hint(), size(22., 22.));
    assert!(busy.is_running());
    assert_eq!(busy.tick(0), Some(0.));
    assert_eq!(busy.tick(250_000_000), Some(90.));
    assert_eq!(busy.tick(1_000_000_000), Some(0.));
    busy.set_duration(Duration::from_secs(2));
    assert_eq!(busy.tick(1_000_000_000), Some(180.));
    busy.set_visible(false);
    assert_eq!(busy.tick(1_100_000_000), None);
    busy.set_visible(true);
    assert_eq!(busy.tick(2_000_000_000), Some(0.));
    busy.set_running(false);
    assert_eq!(busy.tick(2_500_000_000), None);
    busy.set_running(true);
    assert_eq!(busy.tick(3_000_000_000), Some(0.));
    assert_eq!(busy.tick(3_500_000_000), Some(90.));
}

#[test]
fn regression_disabled_slider_cancels_drag_and_does_not_emit_values() {
    let mut slider = Slider::new();
    let presses = Rc::new(RefCell::new(vec![]));
    let moved = Rc::new(RefCell::new(vec![]));
    slider.on_pressed_changed = Some(Box::new({
        let presses = presses.clone();
        move |pressed| presses.borrow_mut().push(pressed)
    }));
    slider.on_moved = Some(Box::new({
        let moved = moved.clone();
        move |value| moved.borrow_mut().push(value)
    }));
    let bounds = size(222., 27.);
    slider.pointer_press(at(111.), bounds);
    assert_eq!(slider.value(), 0.5);
    slider.set_enabled(false);
    assert!(!slider.is_pressed());
    slider.pointer_move(at(211.), bounds);
    slider.pointer_release();
    slider.set_enabled(true);
    slider.pointer_move(at(211.), bounds);
    assert_eq!(slider.value(), 0.5);
    assert_eq!(&*presses.borrow(), &[true, false]);
    assert_eq!(&*moved.borrow(), &[0.5]);
}
