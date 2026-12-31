use lawn_toolkit::ui::{
    geometry::{PointF, RectF, SizeF},
    scroll_bar::{Orientation, ScrollBar},
    scroll_view::position_to_show,
};
use std::time::{Duration, Instant};

fn bar() -> ScrollBar {
    ScrollBar::new(Orientation::Vertical)
}
fn at(y: f64) -> PointF {
    PointF { x: 0.0, y }
}

#[test]
fn corner_padding_keeps_thumb_concentric() {
    assert_eq!(ScrollBar::corner_padding(0.0), 1.0);
    assert_eq!(ScrollBar::corner_padding(12.0), 9.0);
    assert_eq!(ScrollBar::corner_padding(14.0), 11.0);
}
#[test]
fn padded_drag_and_page_have_original_positions() {
    let mut bar = bar();
    bar.set_range(100., 1000., 0.);
    bar.set_padding(40., 4.);
    assert_eq!(bar.handle_length(100.), 32.);
    assert_eq!(bar.pointer_press(at(41.), true, 100.), None);
    assert!(bar.is_dragging());
    assert_eq!(bar.pointer_move(at(53.), 100.), Some(450.));
    assert_eq!(bar.pointer_move(at(1e5), 100.), Some(900.));
    bar.pointer_release();
    assert_eq!(bar.pointer_move(at(53.), 100.), None);
    assert_eq!(bar.pointer_press(at(72.), true, 100.), Some(100.));
    assert_eq!(bar.pointer_press(at(39.), true, 100.), Some(-100.));
}
#[test]
fn proportional_thumb_clamps_overshoot_both_axes() {
    let mut v = bar();
    let mut h = ScrollBar::new(Orientation::Horizontal);
    for bar in [&mut v, &mut h] {
        bar.set_range(200., 400., -26.);
        assert_eq!(bar.handle_start(200.), 1.);
        assert_eq!(bar.handle_length(200.), 99.);
        bar.set_range(200., 400., 250.);
        assert_eq!(bar.handle_start(200.), 100.);
    }
    assert_eq!(
        v.handle_rect(200.),
        RectF {
            x: 1.,
            y: 100.,
            width: 6.,
            height: 99.
        }
    );
    assert_eq!(
        h.handle_rect(200.),
        RectF {
            x: 100.,
            y: 1.,
            width: 99.,
            height: 6.
        }
    );
    assert_eq!(h.pointer_press(PointF { x: 110., y: 0. }, true, 200.), None);
    assert_eq!(h.pointer_move(PointF { x: 11., y: 100. }, 200.), Some(0.));
}
#[test]
fn no_overflow_no_hits_and_short_track_has_no_travel() {
    let mut bar = bar();
    bar.set_range(100., 100., 0.);
    assert!(!bar.is_needed());
    assert_eq!(bar.pointer_press(at(5.), true, 100.), None);
    assert!(!bar.is_dragging());
    bar.set_range(30., 1000., 0.);
    assert_eq!(bar.handle_length(30.), 28.);
    assert_eq!(bar.pointer_press(at(5.), false, 30.), None);
    assert!(!bar.is_dragging());
    bar.pointer_press(at(5.), true, 30.);
    assert_eq!(bar.pointer_move(at(500.), 30.), None);
    bar.set_padding(45., 45.);
    assert_eq!(bar.handle_length(30.), 0.);
}
#[test]
fn hover_shows_then_hides_after_one_second_and_linear_fade() {
    let mut bar = bar();
    let start = Instant::now();
    let moment = |ms| start + Duration::from_millis(ms);
    bar.set_range(100., 200., 0.);
    bar.pointer_enter();
    bar.update_shown(start);
    bar.update_shown(moment(125));
    assert_eq!(bar.opacity(), 0.5);
    bar.update_shown(moment(250));
    assert_eq!(bar.opacity(), 1.);
    bar.pointer_leave();
    bar.update_shown(moment(300));
    assert_eq!(bar.hide_deadline(), Some(moment(1300)));
    bar.update_shown(moment(1299));
    assert_eq!(bar.opacity(), 1.);
    bar.update_shown(moment(1425));
    assert_eq!(bar.opacity(), 0.5);
    bar.update_shown(moment(1550));
    assert_eq!(bar.opacity(), 0.);
    assert_eq!(bar.hide_deadline(), None);
}
#[test]
fn always_shown_and_reenter_cancel_pending_hide() {
    let mut bar = bar();
    let start = Instant::now();
    bar.set_range(100., 300., 0.);
    bar.set_always_shown(true);
    bar.update_shown(start);
    bar.update_shown(start + Duration::from_millis(250));
    assert_eq!(bar.opacity(), 1.);
    bar.set_always_shown(false);
    bar.update_shown(start + Duration::from_millis(300));
    assert!(bar.hide_deadline().is_some());
    bar.pointer_enter();
    bar.update_shown(start + Duration::from_millis(400));
    assert_eq!(bar.hide_deadline(), None);
    bar.update_shown(start + Duration::from_secs(2));
    assert_eq!(bar.opacity(), 1.);
}
#[test]
fn ensure_visible_moves_only_the_necessary_axis_and_edge() {
    let viewport = SizeF {
        width: 100.,
        height: 80.,
    };
    let old = PointF { x: 4., y: 9. };
    let rect = RectF {
        x: 10.,
        y: 15.,
        width: 30.,
        height: 40.,
    };
    assert_eq!(position_to_show(old, viewport, rect), old);
    assert_eq!(
        position_to_show(
            old,
            viewport,
            RectF {
                x: 0.,
                y: 100.,
                ..rect
            }
        ),
        PointF { x: 0., y: 60. }
    );
    assert_eq!(
        position_to_show(
            old,
            viewport,
            RectF {
                x: 140.,
                y: 0.,
                ..rect
            }
        ),
        PointF { x: 70., y: 0. }
    );
}

#[test]
fn regression_scrollbar_cancels_drag_when_content_no_longer_overflows() {
    let mut bar = bar();
    bar.set_range(100., 1000., 0.);
    bar.pointer_press(at(5.), true, 100.);
    assert!(bar.is_dragging());
    bar.set_range(100., 80., 0.);
    assert!(!bar.is_dragging());
    // An asynchronous reload must not resurrect the old drag.
    bar.set_range(100., 1000., 0.);
    assert_eq!(bar.pointer_move(at(70.), 100.), None);
}
