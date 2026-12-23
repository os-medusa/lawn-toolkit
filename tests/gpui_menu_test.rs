// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    App, Bounds, Context, FocusHandle, Focusable, KeyDownEvent, MouseButton, Pixels, Point,
    TestApp, Window, WindowBounds, WindowOptions, div, point, prelude::*, px, size,
};
use lawn_toolkit::ui::{
    self,
    combo_box::{ComboBox, completed, find},
    drop_down_popup::DropDownPopup,
    menu::Menu,
    row_combo_box::RowComboBox,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
fn setup() -> TestApp {
    let mut app = TestApp::new();
    app.update(ui::init);
    app
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(512.), px(420.)),
        ))),
        ..Default::default()
    }
}
fn p(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}
#[test]
fn menu_navigation_opens_submenus_and_closes_before_activating() {
    let mut app = setup();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let c = calls.clone();
    let mut window = app.open_window_with_options(frame(), move |w, cx| {
        let mut m = Menu::new();
        m.add_separator();
        m.add_item("Disabled", || {}, "");
        m.set_item_enabled(1, false);
        let sub = m.add_submenu("File");
        let act = c.clone();
        sub.add_item("Open", move || act.borrow_mut().push("choose"), "Ctrl+O");
        let closed = c.clone();
        sub.on_closed = Some(Rc::new(move || closed.borrow_mut().push("sub close")));
        m.on_closed = Some(Rc::new(move || c.borrow_mut().push("root close")));
        m.popup(p(20., 20.), w, cx);
        m
    });
    window.draw();
    window.simulate_keystroke("down");
    assert_eq!(window.read(|m, _| m.current_item()), Some(2));
    window.draw();
    window.simulate_keystroke("right");
    window.draw();
    assert!(window.read(|m, _| m.submenu(2).unwrap().is_open()));
    window.simulate_keystroke("enter");
    window.draw();
    assert_eq!(*calls.borrow(), ["sub close", "root close", "choose"]);
    assert!(!window.read(|m, _| m.is_open()));
    window.simulate_keystroke("enter");
    assert_eq!(calls.borrow().len(), 3);
}
#[test]
fn release_chooses_row_and_outside_press_dismisses_without_activating() {
    let mut app = setup();
    let counter = Rc::new(Cell::new(0));
    let n = counter.clone();
    let mut window = app.open_window_with_options(frame(), |w, cx| {
        let mut m = Menu::new();
        m.add_item("One", || {}, "");
        m.add_item("Two", move || n.set(n.get() + 1), "");
        m.popup(p(20., 20.), w, cx);
        m
    });
    window.draw();
    window.simulate_mouse_move(p(40., 60.));
    window.draw();
    window.simulate_click(p(40., 60.), MouseButton::Left);
    assert_eq!(counter.get(), 1);
    assert!(!window.read(|m, _| m.is_open()));
    window.update(|m, w, cx| m.popup(p(20., 20.), w, cx));
    window.draw();
    window.simulate_mouse_down(p(350., 250.), MouseButton::Left);
    assert!(!window.read(|m, _| m.is_open()));
    assert_eq!(counter.get(), 1);
}
#[test]
fn combo_mouse_keyboard_selection_and_editable_acceptance() {
    let mut app = setup();
    let ns = Rc::new(RefCell::new(Vec::new()));
    let n = ns.clone();
    let accepted = Rc::new(Cell::new(0));
    let a = accepted.clone();
    let mut window = app.open_window_with_options(frame(), |_, _| {
        let mut v = ComboBox::new(vec!["Andale".into(), "Noto Sans".into(), "Noto".into()]);
        v.on_activated = Some(Rc::new(move |i| n.borrow_mut().push(i)));
        v.on_accepted = Some(Rc::new(move || a.set(a.get() + 1)));
        v
    });
    window.draw();
    window.simulate_mouse_down(p(24., 16.), MouseButton::Left);
    assert!(window.read(|m, _| m.is_menu_open()));
    window.draw();
    window.simulate_mouse_up(p(24., 16.), MouseButton::Left);
    window.simulate_keystroke("down");
    window.simulate_keystroke("enter");
    window.draw();
    assert_eq!(window.read(|m, _| m.current_index()), 1);
    assert_eq!(*ns.borrow(), [1]);
    window.simulate_keystroke("f4");
    window.draw();
    assert!(window.read(|m, _| m.is_menu_open()));
    window.simulate_keystroke("escape");
    window.draw();
    window.update(|v, w, cx| {
        v.set_editable(true, w, cx);
        v.set_current_index(-1, w, cx);
        v.field().unwrap().focus_handle(cx).focus(w, cx);
    });
    window.draw();
    window.simulate_keystroke("n");
    window.draw();
    assert_eq!(window.read(|m, c| m.edit_text(c)), "noto");
    assert_eq!(
        window.read(|m, c| m.field().unwrap().read(c).field.selected_text().to_owned()),
        "oto"
    );
    window.simulate_keystroke("enter");
    assert_eq!(accepted.get(), 1);
    assert_eq!(window.read(|v, _| v.current_index()), 2);
    assert_eq!(*ns.borrow(), [1]);
}
#[test]
fn row_combo_override_and_clear_do_not_activate() {
    let mut app = setup();
    let ns = Rc::new(Cell::new(0));
    let n = ns.clone();
    let mut window = app.open_window_with_options(frame(), |_, _| {
        let mut v = RowComboBox::new(vec!["Small".into(), "Large".into()]);
        v.set_display_text(Some("Size".into()));
        v.set_current_index(-1);
        v.on_activated = Some(Rc::new(move |i| n.set(i + 1)));
        v
    });
    window.draw();
    assert_eq!(window.read(|v, _| v.current_index()), -1);
    window.simulate_mouse_down(p(12., 10.), MouseButton::Left);
    window.draw();
    window.simulate_mouse_up(p(12., 10.), MouseButton::Left);
    window.simulate_keystroke("end");
    window.simulate_keystroke("enter");
    assert_eq!(ns.get(), 2);
    assert_eq!(window.read(|v, _| v.current_text().to_owned()), "Large");
}
#[test]
fn icu_casefold_and_utf16_shortest_completion() {
    let items = ["Straße", "Strauch", "Noto Sans", "Noto", "𐐀bc"].map(str::to_owned);
    assert_eq!(find(&items, "STRASSE"), Some(0));
    assert_eq!(completed(&items, "nO"), "nOto");
    assert_eq!(completed(&items, "𐐨"), "𐐨bc");
}
struct Content {
    focus: FocusHandle,
    count: usize,
}
impl Focusable for Content {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for Content {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("content")
            .w(px(120.))
            .h(px(60.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && v.count == 0 {
                    v.count += 1;
                    cx.stop_propagation();
                    cx.notify()
                }
            }))
    }
}
#[test]
fn dropdown_content_keeps_identity_and_gets_escape_before_popup() {
    let mut app = setup();
    let mut window = app.open_window_with_options(frame(), |w, cx| {
        let content = cx.new(|cx| Content {
            focus: cx.focus_handle(),
            count: 0,
        });
        let mut popup = DropDownPopup::new();
        popup.set_focusable_content(content, cx);
        popup.popup_for(Bounds::new(p(5., 5.), size(px(60.), px(20.))), 3., w, cx);
        popup
    });
    window.draw();
    window.simulate_keystroke("escape");
    assert!(window.read(|m, _| m.is_open()));
    window.draw();
    window.simulate_keystroke("escape");
    assert!(!window.read(|m, _| m.is_open()));
    window
        .update(|v, w, cx| v.popup_for(Bounds::new(p(5., 5.), size(px(60.), px(20.))), 3., w, cx));
    window.draw();
    window.simulate_keystroke("escape");
    assert!(!window.read(|m, _| m.is_open()));
}
