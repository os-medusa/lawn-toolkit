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

#[test]
fn pressed_document_survives_removal_and_slow_drag_scrolls_from_the_edge() {
    use lawn_toolkit::ui::window_tab_bar::{TabPointerButton as B, WindowTabEvent as E};
    let mut bar = hosted(660., 3);
    let at = |x, y| PointF { x, y };
    bar.pointer_press(at(550., 15.), B::Left);
    assert!(bar.pointer_move(at(543., 15.), at(543., 15.)).is_empty());
    assert_eq!(
        bar.pointer_move(at(530., 15.), at(530., 15.)),
        vec![E::CurrentChanged(2)]
    );
    bar.remove_tab(0);
    assert!(matches!(
        bar.pointer_release(at(520., 15.), at(520., 15.), B::Left),
        Some(E::MoveRequested(1, _))
    ));
    assert_eq!(bar.current_index(), 1);
    let mut crowded = hosted(300., 5);
    crowded.pointer_press(at(50., 15.), B::Left);
    crowded.pointer_move(at(295., 15.), at(295., 15.));
    crowded.tick(10.);
    crowded.tick(310.);
    assert_eq!(crowded.tab_rect(0).x, 160.); // dragged tab held on the right
    assert!(!crowded.scroll(0., 200.)); // wheel is ignored while dragging
    assert!(matches!(
        crowded.pointer_release(at(295., 15.), at(295., 15.), B::Left),
        Some(E::MoveRequested(0, 2))
    ));
}

#[test]
fn regression_tab_drag_ignores_unrelated_button_release() {
    use lawn_toolkit::ui::window_tab_bar::{TabPointerButton as B, WindowTabEvent as E};
    let at = |x| PointF { x, y: 15. };
    let mut bar = hosted(660., 3);
    assert!(bar.pointer_press(at(100.), B::Left));
    bar.pointer_move(at(350.), at(350.));
    assert!(!bar.pointer_press(at(350.), B::Right));
    assert_eq!(bar.pointer_release(at(350.), at(350.), B::Right), None);
    assert_eq!(
        bar.pointer_release(at(350.), at(350.), B::Left),
        Some(E::MoveRequested(0, 1))
    );
}

#[test]
fn regression_tab_click_survives_unrelated_button_release() {
    use lawn_toolkit::ui::window_tab_bar::{TabPointerButton as B, WindowTabEvent as E};
    let at = PointF { x: 350., y: 15. };
    let mut bar = hosted(660., 3);
    assert!(bar.pointer_press(at, B::Left));
    assert_eq!(bar.pointer_release(at, at, B::Right), None);
    assert_eq!(
        bar.pointer_release(at, at, B::Left),
        Some(E::CurrentChanged(1))
    );
}

#[test]
fn regression_tab_drag_follows_document_across_external_reorder() {
    use lawn_toolkit::ui::window_tab_bar::{TabPointerButton as B, WindowTabEvent as E};
    let at = |x| PointF { x, y: 15. };
    let mut bar = hosted(660., 3);
    assert!(bar.pointer_press(at(330.), B::Left));
    assert_eq!(
        bar.pointer_move(at(550.), at(550.)),
        vec![E::CurrentChanged(1)]
    );
    // A model update from the application moves another tab while the
    // pointer gesture is active. The dragged document is still "1".
    bar.move_tab(0, 2);
    assert_eq!(bar.tab_title(0), "1");
    assert_eq!(
        bar.pointer_release(at(550.), at(550.), B::Left),
        Some(E::MoveRequested(0, 2))
    );
}
