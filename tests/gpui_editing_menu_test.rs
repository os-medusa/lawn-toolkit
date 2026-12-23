// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, MouseButton, TestApp, TestAppWindow, WindowBounds, WindowOptions, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    text_area::TextArea,
    text_field::{EchoMode, TextField},
    text_field_view::{TextFieldEvent, TextFieldView},
};
fn setup(text: &str, area: bool) -> (TestApp, TestAppWindow<TextFieldView>) {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut window = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(520.), px(430.)),
            ))),
            ..Default::default()
        },
        |w, cx| {
            if area {
                TextArea::new(text).into_view(w, cx)
            } else {
                TextFieldView::new(TextField::new(text), w, cx)
            }
        },
    );
    window.draw();
    (app, window)
}
fn right(w: &mut TestAppWindow<TextFieldView>) {
    w.simulate_click(point(px(20.), px(14.)), MouseButton::Right);
    w.draw();
    assert!(w.read(|field, _| field.context_menu().is_some()));
}
fn rows(w: &TestAppWindow<TextFieldView>) -> Vec<(String, bool, bool, bool)> {
    w.read(|field, cx| {
        field
            .context_menu()
            .unwrap()
            .read(cx)
            .items()
            .iter()
            .map(|row| (row.text.clone(), row.enabled, row.visible, row.separator))
            .collect()
    })
}
#[test]
fn right_click_preserves_selection_and_uses_native_cut_undo_copy_actions() {
    let (mut app, mut w) = setup("hello", false);
    w.simulate_click(point(px(25.), px(15.)), MouseButton::Left);
    w.simulate_keystroke("ctrl-a");
    right(&mut w);
    assert_eq!(w.read(|f, _| f.field.selected_text().to_owned()), "hello");
    let r = rows(&w);
    assert_eq!(
        r.iter()
            .filter(|row| row.2 && !row.3)
            .map(|row| row.0.as_str())
            .collect::<Vec<_>>(),
        [
            "Undo",
            "Redo",
            "Cut",
            "Copy",
            "Paste",
            "Delete",
            "Select All"
        ]
    );
    assert_eq!(
        (r[0].1, r[1].1, r[3].1, r[4].1, r[5].1, r[6].1),
        (false, false, true, true, true, true)
    );
    w.simulate_keystroke("down");
    w.simulate_keystroke("enter");
    w.draw();
    assert_eq!(w.read(|f, _| f.field.text().to_owned()), "");
    assert_eq!(
        app.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap()),
        "hello"
    );
    right(&mut w);
    assert!(rows(&w)[0].1);
    w.simulate_keystroke("down");
    w.simulate_keystroke("enter");
    w.draw();
    assert_eq!(w.read(|f, _| f.field.text().to_owned()), "hello");
    w.simulate_keystroke("ctrl-a");
    right(&mut w);
    w.simulate_keystroke("escape");
    assert_eq!(w.read(|f, _| f.field.selected_text().to_owned()), "hello");
    assert!(w.read(|f, _| f.context_menu().is_none()));
    w.simulate_mouse_down(point(px(500.), px(390.)), MouseButton::Left);
}
#[test]
fn read_only_and_password_menu_uses_original_visibility_and_never_copies_passwords() {
    let (mut app, mut w) = setup("secret", false);
    w.update(|v, _, cx| {
        v.field.read_only = true;
        v.field.select_all();
        cx.notify();
    });
    right(&mut w);
    assert_eq!(
        rows(&w)
            .iter()
            .filter(|r| r.2 && !r.3)
            .map(|r| r.0.as_str())
            .collect::<Vec<_>>(),
        ["Copy", "Select All"]
    );
    w.simulate_keystroke("down");
    w.simulate_keystroke("enter");
    w.draw();
    assert_eq!(
        app.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap()),
        "secret"
    );
    w.update(|v, _, cx| {
        v.field.read_only = false;
        v.field.set_echo_mode(EchoMode::Password);
        v.field.select_all();
        cx.notify();
    });
    right(&mut w);
    let r = rows(&w);
    assert!(!r[3].1 && !r[4].1);
    assert!(r[5].1 && r[6].1);
    w.simulate_keystroke("down");
    w.simulate_keystroke("enter");
    w.draw();
    assert_eq!(w.read(|f, _| f.field.text().to_owned()), "secret");
    w.update(|v, _, cx| {
        v.field.context_menu_enabled = false;
        cx.notify();
    });
    w.simulate_click(point(px(20.), px(14.)), MouseButton::Right);
    w.draw();
    assert!(w.read(|f, _| f.context_menu().is_none()));
}
#[test]
fn text_area_context_menu_delete_and_undo_emit_the_normal_edit_events() {
    let (mut app, mut w) = setup("one\ntwo", true);
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let observed = events.clone();
    let _sub = w.update(|_, _, cx| {
        cx.subscribe(&cx.entity(), move |_, _, ev: &TextFieldEvent, _| {
            observed.borrow_mut().push(*ev)
        })
    });
    w.simulate_click(point(px(10.), px(10.)), MouseButton::Left);
    w.simulate_keystroke("ctrl-a");
    right(&mut w);
    // "End" selects Select All, "Up" skips the separator to Delete.
    w.simulate_keystroke("end");
    w.simulate_keystroke("up");
    w.simulate_keystroke("enter");
    w.draw();
    assert_eq!(w.read(|v, _| v.field.text().to_owned()), "");
    assert_eq!(
        events
            .borrow()
            .iter()
            .filter(|&&ev| ev == TextFieldEvent::Edited)
            .count(),
        1
    );
    right(&mut w);
    w.simulate_keystroke("home");
    w.simulate_keystroke("enter");
    w.draw();
    assert_eq!(w.read(|v, _| v.field.text().to_owned()), "one\ntwo");
    assert_eq!(
        events
            .borrow()
            .iter()
            .filter(|&&ev| ev == TextFieldEvent::Edited)
            .count(),
        2
    );
    let _ = &mut app;
}

#[test]
fn native_text_hold_selects_word_then_extends_along_margin_and_reopens_menu() {
    use gpui::{TouchEvent, TouchId, TouchPhase};
    let (app, mut w) = setup("hello there world", false);
    let send = |phase, x: f32, y: f32| TouchEvent {
        id: TouchId(90),
        phase,
        position: point(px(x), px(y)),
        ..Default::default()
    };
    w.simulate_event(send(TouchPhase::Started, 20., 14.));
    app.advance_clock(std::time::Duration::from_millis(700));
    app.run_until_parked();
    w.draw();
    assert_eq!(w.read(|v, _| v.field.selected_text().to_owned()), "hello");
    assert!(w.read(|v, _| v.context_menu().is_some()));
    // As in the source test: a horizontal slide across the frame's own
    // margin commits the held gesture to word selection, not the menu.
    w.simulate_event(send(TouchPhase::Moved, 30., 14.));
    w.draw();
    assert!(w.read(|v, _| v.context_menu().is_none()));
    w.simulate_event(send(TouchPhase::Moved, 210., 14.));
    w.draw();
    assert_eq!(
        w.read(|v, _| v.field.selected_text().to_owned()),
        "hello there world"
    );
    w.simulate_event(send(TouchPhase::Ended, 210., 14.));
    w.draw();
    assert!(w.read(|v, _| v.context_menu().is_some()));
    assert_eq!(
        w.read(|v, _| v.field.selected_text().to_owned()),
        "hello there world"
    );
}

#[test]
fn area_selection_continues_outside_the_viewport_and_scrolls_until_release() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let text = (0..50)
        .map(|i| format!("row {i:02} some text"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut w = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(520.), px(430.)),
            ))),
            ..Default::default()
        },
        |w, cx| {
            let mut a = TextArea::new(text);
            a.style.viewport_height = Some(70.);
            a.into_view(w, cx)
        },
    );
    w.draw();
    w.simulate_mouse_down(point(px(10.), px(12.)), MouseButton::Left);
    w.simulate_mouse_move(point(px(70.), px(110.)));
    w.draw();
    let initial = w.read(|v, _| v.field.selection().end);
    for _ in 0..4 {
        app.advance_clock(std::time::Duration::from_millis(30));
        app.run_until_parked();
        w.draw();
    }
    let extended = w.read(|v, _| v.field.selection().end);
    assert!(extended > initial, "initial={initial}, extended={extended}");
    w.simulate_mouse_up(point(px(70.), px(110.)), MouseButton::Left);
    w.draw();
    let end = w.read(|v, _| v.field.selection().end);
    app.advance_clock(std::time::Duration::from_millis(120));
    w.draw();
    assert_eq!(w.read(|v, _| v.field.selection().end), end);
}

#[test]
fn held_contact_can_enter_existing_edit_menu_and_copy_the_word() {
    use gpui::{TouchEvent, TouchId, TouchPhase};
    let (mut app, mut w) = setup("hello there", false);
    let send = |phase, p| TouchEvent {
        id: TouchId(91),
        phase,
        position: p,
        ..Default::default()
    };
    w.simulate_event(send(TouchPhase::Started, point(px(20.), px(14.))));
    app.advance_clock(std::time::Duration::from_millis(700));
    app.run_until_parked();
    w.draw();
    let copy = w.read(|f, cx| {
        let bounds = f.context_menu().unwrap().read(cx).surface_bounds().unwrap();
        // Undo, Redo, separator, Cut, Copy.
        point(
            bounds.left() + px(35.),
            bounds.top() + px(5. + 26. * 3. + 12. + 13.),
        )
    });
    w.simulate_event(send(TouchPhase::Moved, copy));
    w.draw();
    assert_eq!(
        w.read(|f, cx| f.context_menu().unwrap().read(cx).current_item()),
        Some(4)
    );
    w.simulate_event(send(TouchPhase::Ended, copy));
    w.draw();
    assert!(w.read(|f, _| f.context_menu().is_none()));
    assert_eq!(
        app.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap()),
        "hello"
    );
}
