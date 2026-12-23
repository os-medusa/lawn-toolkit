// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native port of upstream SearchFieldClears and pointer press/release regressions.
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, IntoElement, MouseButton, ParentElement,
    Render, Styled, TestApp, TestAppWindow, Window, WindowBounds, WindowOptions, div, point, px,
    size,
};
use lawn_toolkit::ui::{
    self,
    search_field::SearchField,
    text_field_view::{TextFieldEvent, TextFieldView},
};
use std::{cell::RefCell, rc::Rc};

struct Host {
    field: Entity<TextFieldView>,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Different real layout height from the field's 35px preferred hint.
        div().size_full().child(
            div()
                .flex()
                .flex_col()
                .w(px(200.))
                .h(px(30.))
                .child(self.field.clone()),
        )
    }
}
fn setup(text: &str) -> (TestApp, TestAppWindow<Host>, Entity<TextFieldView>) {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut win = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(300.), px(60.)),
            ))),
            ..Default::default()
        },
        |w, cx| Host {
            field: cx.new(|cx| {
                let mut search = SearchField::new("Search");
                search.field.set_text(text);
                search.into_view(w, cx)
            }),
        },
    );
    win.draw();
    let entity = win.read(|h, _| h.field.clone());
    (app, win, entity)
}
#[test]
fn search_clears_on_native_release_inside_extended_hit_margin_and_can_type_again() {
    let (mut app, mut w, e) = setup("");
    let events = Rc::new(RefCell::new(Vec::new()));
    let observed = events.clone();
    let _subscription = app.update(|cx| {
        cx.subscribe(&e, move |_, event: &TextFieldEvent, _| {
            observed.borrow_mut().push(*event)
        })
    });
    w.simulate_click(point(px(100.), px(15.)), MouseButton::Left);
    w.simulate_input("abc");
    w.draw();
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "abc");
    events.borrow_mut().clear();
    // 5px before the 14px glyph: outside the glyph, inside its 7px hit extension.
    let p = point(px(200. - 12. - 14. - 5.), px(15.));
    w.simulate_mouse_down(p, MouseButton::Left);
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "abc");
    w.simulate_mouse_up(p, MouseButton::Left);
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "");
    assert_eq!(&*events.borrow(), &[TextFieldEvent::Changed]);
    w.draw();
    w.simulate_click(p, MouseButton::Left);
    w.simulate_input("x");
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "x");
}
#[test]
fn search_cancelled_release_keeps_text_and_clear_press_focuses_without_moving_cursor() {
    let (mut app, mut w, e) = setup("text");
    app.update_entity(&e, |f, cx| {
        f.field.set_cursor(1, false);
        cx.notify();
    });
    w.draw();
    let p = point(px(182.), px(15.));
    w.simulate_mouse_down(p, MouseButton::Left);
    assert!(w.update(|h, w, cx| h.field.read(cx).focus_handle(cx).is_focused(w)));
    assert_eq!(app.read_entity(&e, |f, _| f.field.cursor_position()), 1);
    w.simulate_mouse_move(point(px(245.), px(15.)));
    w.simulate_mouse_up(point(px(245.), px(15.)), MouseButton::Left);
    assert_eq!(
        app.read_entity(&e, |f, _| f.field.text().to_owned()),
        "text"
    );
    w.draw();
    // A parent field press followed by a release over the button does not activate it.
    w.simulate_mouse_down(point(px(75.), px(15.)), MouseButton::Left);
    w.simulate_mouse_up(p, MouseButton::Left);
    assert_eq!(
        app.read_entity(&e, |f, _| f.field.text().to_owned()),
        "text"
    );
    w.draw();
    // Disabled buttons cannot clear. Read-only, by contrast, prevents edits
    // to the text, not the original clear button's programmatic setText({}).
    app.update_entity(&e, |f, cx| {
        f.field.enabled = false;
        cx.notify();
    });
    w.draw();
    w.simulate_click(p, MouseButton::Left);
    assert_eq!(
        app.read_entity(&e, |f, _| f.field.text().to_owned()),
        "text"
    );
    app.update_entity(&e, |f, cx| {
        f.field.enabled = true;
        f.field.read_only = true;
        cx.notify();
    });
    w.draw();
    w.simulate_click(p, MouseButton::Right);
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "");
    assert!(app.read_entity(&e, |f, _| f.context_menu().is_none()));
}
#[test]
fn search_clear_hit_rect_tracks_actual_height_and_custom_metrics() {
    let (mut app, mut w, e) = setup("a");
    app.update_entity(&e, |f, cx| {
        f.search_style
            .as_mut()
            .unwrap()
            .set_icon_metrics(19., 2., 4.);
        cx.notify();
    });
    w.draw();
    let x = px(200. - 19. - 7.);
    // Actual height 30 -> glyph center Y=15 -> hit top Y=4, not 6.5.
    w.simulate_click(point(x, px(3.)), MouseButton::Left);
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "a");
    w.draw();
    w.simulate_click(point(x, px(5.)), MouseButton::Left);
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "");
}

#[test]
fn search_clear_uses_native_touch_taps_and_long_hold_not_text_selection() {
    use gpui::{TouchEvent, TouchId, TouchPhase};
    let (app, mut w, e) = setup("abc");
    let p = point(px(182.), px(15.));
    let send = |phase| TouchEvent {
        id: TouchId(99),
        phase,
        position: p,
        ..Default::default()
    };
    w.simulate_event(send(TouchPhase::Started));
    w.simulate_event(send(TouchPhase::Ended));
    w.draw();
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "");
    w.update(|h, w, cx| h.field.update(cx, |f, cx| f.set_text("abc", w, cx)));
    w.draw();
    w.simulate_event(send(TouchPhase::Started));
    app.advance_clock(std::time::Duration::from_millis(700));
    app.run_until_parked();
    w.draw();
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "");
    assert!(app.read_entity(&e, |f, _| f.context_menu().is_none()));
    w.simulate_event(send(TouchPhase::Ended));
    w.draw();
    assert_eq!(app.read_entity(&e, |f, _| f.field.text().to_owned()), "");
}
