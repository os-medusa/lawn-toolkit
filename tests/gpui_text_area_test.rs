// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Context, Entity, EntityInputHandler, Focusable, IntoElement, ParentElement, Render,
    Styled, TestApp, TestAppWindow, Window, div, px,
};
use lawn_toolkit::ui::{
    self,
    text_area::TextArea,
    text_field_view::{TextFieldEvent, TextFieldView},
};
use std::{cell::Cell, rc::Rc};
struct Host(Entity<TextFieldView>);
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child(self.0.clone())
    }
}
fn setup() -> (TestApp, TestAppWindow<Host>, Entity<TextFieldView>) {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut window =
        app.open_window(|window, cx| Host(cx.new(|cx| TextArea::default().into_view(window, cx))));
    let ent = window.read(|h, _| h.0.clone());
    window.update(|_, w, cx| ent.read(cx).focus_handle(cx).focus(w, cx));
    window.draw();
    (app, window, ent)
}
#[test]
fn native_focus_insert_return_and_clipboard_selection() {
    let (mut app, mut w, e) = setup();
    w.simulate_input("abc");
    w.simulate_keystroke("enter");
    w.simulate_input("def");
    w.draw();
    assert_eq!(
        app.read_entity(&e, |v, _| v.field.text().to_owned()),
        "abc\ndef"
    );
    w.simulate_keystroke("ctrl-a");
    w.simulate_keystroke("ctrl-c");
    assert_eq!(
        app.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap()),
        "abc\ndef"
    );
    w.simulate_keystroke("right");
    w.simulate_keystroke("ctrl-v");
    assert_eq!(
        app.read_entity(&e, |v, _| v.field.text().to_owned()),
        "abc\ndefabc\ndef"
    );
}
#[test]
fn navigation_keeps_visual_column_across_short_lines() {
    let (app, mut w, e) = setup();
    w.update(|_, w, cx| {
        e.update(cx, |v, cx| {
            v.set_text("abcdef\nabcdef\nab", w, cx);
            v.field.set_cursor(4, false);
            cx.notify()
        })
    });
    w.draw();
    for (key, offset) in [("down", 11), ("down", 16), ("up", 11), ("shift-up", 4)] {
        w.simulate_keystroke(key);
        w.draw();
        assert_eq!(
            app.read_entity(&e, |v, _| v.field.cursor_position()),
            offset,
            "{key}"
        );
    }
    assert_eq!(
        app.read_entity(&e, |v, _| v.field.selected_text().to_owned()),
        "ef\nabcd"
    );
}
#[test]
fn native_preedit_is_not_published_as_a_document_edit() {
    let (mut app, mut w, e) = setup();
    let count = Rc::new(Cell::new(0));
    let changes = count.clone();
    let _sub = app.update(|cx| {
        cx.subscribe(&e, move |_, ev: &TextFieldEvent, _| {
            if *ev == TextFieldEvent::Changed {
                changes.set(changes.get() + 1)
            }
        })
    });
    w.update(|_, w, cx| {
        e.update(cx, |v, cx| {
            EntityInputHandler::replace_and_mark_text_in_range(
                v,
                None,
                "美\n好",
                Some(1..2),
                w,
                cx,
            );
            assert_eq!(v.field.text(), "");
            assert_eq!(EntityInputHandler::marked_text_range(v, w, cx), Some(0..3));
        })
    });
    assert_eq!(count.get(), 0);
    w.draw();
    w.update(|_, w, cx| {
        e.update(cx, |v, cx| {
            EntityInputHandler::replace_text_in_range(v, None, "OK\n行", w, cx)
        })
    });
    assert_eq!(
        app.read_entity(&e, |v, _| v.field.text().to_owned()),
        "OK\n行"
    );
    assert_eq!(count.get(), 1);
}
#[test]
fn natural_height_grows_by_exactly_one_line_and_wrap_is_measured() {
    let (_app, mut w, e) = setup();
    w.update(|_, w, cx| {
        e.update(cx, |v, cx| {
            v.set_text("First line", w, cx);
            let one = v.area_height_for_width(px(200.), w, cx).unwrap();
            v.set_text("First line\nSecond", w, cx);
            let two = v.area_height_for_width(px(200.), w, cx).unwrap();
            assert_eq!(two, (one - px(12.)) * 2. + px(12.));
            v.set_text("several separate words that wrap", w, cx);
            assert!(
                v.area_height_for_width(px(60.), w, cx) > v.area_height_for_width(px(400.), w, cx)
            );
        })
    })
}
