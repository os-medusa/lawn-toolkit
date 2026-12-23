// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
// Based on the SegmentedControl cases in tests/controls_test.cpp.
use lawn_toolkit::ui::{
    color_id::ColorId,
    geometry::{PointF, RectF},
    segmented_control::{SegmentedControl, Style},
    theme::Theme,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

fn bar(style: Style) -> SegmentedControl {
    SegmentedControl::new(vec!["A".into(), "B".into(), "C".into()], style)
}
const TRACK: RectF = RectF {
    x: 0.0,
    y: 0.0,
    width: 304.0,
    height: 36.0,
};

#[test]
fn styles_keep_original_height_and_hints() {
    let s = bar(Style::Segmented);
    let t = bar(Style::Tabs);
    assert_eq!(s.padding(), 2.0);
    assert_eq!(t.padding(), 0.0);
    let theme = Theme::light();
    let widths = |s: &str| match s {
        "A" => 1.0,
        "B" => 2.0,
        _ => 5.0,
    };
    assert_eq!(s.size_hint(&theme, widths).height, 36.0);
    assert_eq!(t.size_hint(&theme, widths).height, 38.0);
    assert_eq!(
        s.size_hint(&theme, widths).width,
        8.0 + 4.0 + theme.small_spacing
    );
}
#[test]
fn matching_release_picks_once_without_programmatic_callback() {
    let mut s = bar(Style::Segmented);
    let v = Rc::new(RefCell::new(Vec::new()));
    s.on_current_changed = Some(Box::new({
        let v = v.clone();
        move |i| v.borrow_mut().push(i)
    }));
    let now = Instant::now();
    s.press(Some(0), now);
    s.release(Some(0), now);
    s.press(Some(1), now);
    s.release(Some(2), now);
    assert!(v.borrow().is_empty());
    s.press(Some(2), now);
    s.release(Some(2), now);
    assert_eq!(*v.borrow(), [2]);
    assert_eq!(s.current_index(), 2);
    s.set_current_index(1, false);
    s.set_current_index(42, false);
    assert_eq!(s.current_index(), 1);
    assert_eq!(*v.borrow(), [2]);
    s.set_enabled(false);
    s.press(Some(0), now);
    s.release(Some(0), now);
    assert_eq!(s.current_index(), 1);
}
#[test]
fn held_press_appears_at_fifty_ms_and_cancels() {
    let mut s = bar(Style::Segmented);
    let t = Instant::now();
    s.press(Some(1), t);
    s.tick(t + Duration::from_millis(49));
    assert_eq!(s.text_color_id(1), ColorId::Text);
    s.tick(t + Duration::from_millis(50));
    assert_eq!(s.text_color_id(1), ColorId::SegmentedControlTextPressed);
    s.release(None, t + Duration::from_millis(55));
    assert_eq!(s.text_color_id(1), ColorId::Text);
    assert_eq!(s.current_index(), 0);
}
#[test]
fn exact_insets_and_empty_items() {
    let mut s = bar(Style::Segmented);
    for inset in [2.0, 0.0, 3.5] {
        s.set_plate_inset(inset);
        for i in 0..3 {
            s.set_current_index(i, false);
            let r = s.plate_rect(TRACK);
            assert_eq!(
                (r.x, r.y, r.width, r.height),
                (
                    2.0 + i as f64 * 100.0 + inset,
                    2.0 + inset,
                    100.0 - 2.0 * inset,
                    32.0 - 2.0 * inset
                )
            );
        }
    }
    assert_eq!(s.item_at(PointF { x: 102.0, y: 10.0 }, TRACK), Some(1));
    assert_eq!(s.item_at(PointF { x: 302.0, y: 10.0 }, TRACK), None);
    s.set_items(vec![]);
    assert_eq!(s.current_index(), 0);
    assert_eq!(s.plate_rect(TRACK), RectF::default());
}
#[test]
fn glides_stretches_settles_and_can_redirect() {
    let mut s = bar(Style::Segmented);
    let start = Instant::now();
    let mut frame = 0;
    let mut tick = |s: &mut SegmentedControl| {
        s.tick(start + Duration::from_nanos(16_666_667 * frame));
        frame += 1;
    };
    // User interaction starts the glide; it doesn't jump to the last tab.
    s.press(Some(2), start);
    s.release(Some(2), start);
    assert!(s.is_gliding());
    assert_eq!(s.plate_rect(TRACK).x, 4.0);
    let mut widest = 0.0_f64;
    for _ in 0..60 {
        tick(&mut s);
        let r = s.plate_rect(TRACK);
        widest = widest.max(r.width);
        assert!(r.x <= 204.0 + 1e-9);
    }
    assert!(!s.is_gliding());
    assert!(widest > 96.0 * 1.04);
    assert_eq!(s.plate_rect(TRACK).x, 204.0);
    s.set_current_index(0, true);
    for _ in 0..5 {
        tick(&mut s);
    }
    let before = s.plate_rect(TRACK);
    s.set_current_index(2, true);
    assert_eq!(s.plate_rect(TRACK), before);
    tick(&mut s);
    assert!((s.plate_rect(TRACK).x - before.x).abs() < 50.0);
    for _ in 0..60 {
        tick(&mut s);
    }
    assert!(!s.is_gliding());
    assert_eq!(s.plate_rect(TRACK).x, 204.0);
}

#[test]
fn programmatic_pick_before_first_frame_does_not_glide() {
    let mut s = bar(Style::Segmented);
    s.set_current_index(1, true);
    assert!(!s.is_gliding());
    assert_eq!(s.plate_rect(TRACK).x, 104.0);
}
