// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
// Based on the resting layout cases in tests/window_tab_bar_test.cpp.
use lawn_toolkit::ui::{
    geometry::{Margins, PointF, SizeF},
    window_tab_bar::WindowTabBar,
};
fn hosted(width: f64, count: i32) -> WindowTabBar {
    let mut bar = WindowTabBar::new();
    for i in 0..count {
        bar.insert_tab(i, i.to_string());
    }
    bar.layout(SizeF {
        width,
        height: 30.0,
    });
    bar
}
#[test]
fn tabs_share_width_between_limits() {
    let wide = hosted(900.0, 3);
    assert_eq!(wide.tab_rect(1).x, 220.0);
    assert_eq!(wide.track_width(), 660.0);
    let narrow = hosted(300.0, 3);
    assert_eq!(narrow.tab_width(), 140.0);
    assert_eq!(narrow.track_width(), 420.0);
    let mut bar = hosted(900.0, 3);
    bar.set_tab_width_range(140.0, 0.0);
    bar.set_track_insets(Margins {
        left: 6.0,
        top: 4.0,
        right: 40.0,
        bottom: 4.0,
    });
    let r = bar.tab_rect(0);
    assert_eq!((r.x, r.y, r.width, r.height), (6.0, 4.0, 854.0 / 3.0, 22.0));
}
#[test]
fn crowded_strip_scrolls_and_ensures_selected_visible() {
    let mut bar = hosted(300.0, 5);
    bar.set_current_index(4);
    assert_eq!(bar.tab_rect(4).right(), 300.0);
    assert_eq!(bar.index_at_position(PointF { x: 299.0, y: 15.0 }), Some(4));
    assert!(bar.scroll(0.0, -1000.0));
    assert_eq!(bar.tab_rect(0).x, 0.0);
    bar.scroll(200.0, -10.0);
    assert_eq!(bar.tab_rect(0).x, -200.0);
    assert!(!hosted(900.0, 2).scroll(0.0, 100.0));
}
#[test]
fn selection_tracks_document_identity() {
    let mut bar = hosted(660.0, 3);
    bar.set_current_index(1);
    bar.insert_tab(0, "before".into());
    assert_eq!(bar.current_index(), 2);
    bar.move_tab(2, 0);
    assert_eq!(bar.current_index(), 0);
    assert_eq!(bar.tab_title(0), "1");
    bar.set_tab_modified(0, true);
    bar.set_tab_title(0, "change".into());
    bar.move_tab(3, 0);
    assert_eq!(bar.current_index(), 1);
    assert!(bar.tab_modified(1));
    assert_eq!(bar.tab_title(1), "change");
    bar.remove_tab(0);
    assert_eq!(bar.current_index(), 0);
    bar.set_current_index(2);
    bar.remove_tab(2);
    assert_eq!(bar.current_index(), 1);
}
