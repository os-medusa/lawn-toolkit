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

#[test]
fn bubble_arrow_grows_only_its_side_and_uses_original_target_after_clamp() {
    use lawn_toolkit::ui::{bubble_shape::Edge, geometry::PointF};
    let mut app = setup();
    let mut win = app.open_window_with_options(frame(), |w, cx| {
        let mut m = Menu::new();
        m.add_item("Open", || {}, "");
        m.set_available_geometry(Some(Bounds::new(p(0., 0.), size(px(400.), px(300.)))));
        m.set_arrow(Edge::Bottom, PointF { x: 300., y: 260. });
        let small = m.implicit_size(w, cx);
        m.set_arrow_size(14., 8.);
        let large = m.implicit_size(w, cx);
        assert_eq!(large.width, small.width);
        assert_eq!(large.height, small.height + px(2.));
        m.set_continuous_corners(true);
        m.popup_at(p(390., 290.), w, cx);
        m
    });
    win.draw();
    let (bounds, shape) =
        win.read(|m, cx| (m.surface_bounds().unwrap(), m.surface_shape(cx).unwrap()));
    assert_eq!(bounds.right(), px(393.));
    assert_eq!(bounds.bottom(), px(293.));
    assert!((f64::from(bounds.origin.x) + shape.arrow_position - 300.).abs() < 0.01);
    assert_eq!(shape.body_rect().height, shape.height - 8.);
    assert!(shape.arrow_visible());
    assert!(shape.path().contains(PointF {
        x: shape.arrow_position,
        y: shape.height - 2.
    }));
    assert!(!shape.path().contains(PointF {
        x: 2.,
        y: shape.height - 1.
    }));
    win.simulate_mouse_down(p(430., 15.), MouseButton::Left);
    assert!(!win.read(|m, _| m.is_open()));
}

#[test]
fn retained_popup_rounds_anchor_and_content_and_keeps_the_gap_when_flipped() {
    let mut app = setup();
    let mut win = app.open_window_with_options(frame(), |w, cx| {
        let mut popup = DropDownPopup::new();
        popup.set_measure(Some(Rc::new(|_, _| size(px(251.4), px(126.3)))));
        popup.popup_for(
            Bounds::new(p(9.6, 391.6), size(px(50.2), px(20.2))),
            3.,
            w,
            cx,
        );
        popup
    });
    win.draw();
    let b = win.read(|v, _| v.surface_bounds().unwrap());
    assert_eq!(b.size, size(px(252.), px(127.)));
    // A beyond-window host may have room below even if the parent does not:
    // above uses y-3; below uses y+ceil(h)+3. Both use the same integer anchor.
    assert_eq!(b.left(), px(10.));
    assert!(b.bottom() == px(389.) || b.top() == px(416.), "{b:?}");
    win.simulate_mouse_down(p(470., 130.), MouseButton::Left);
    assert!(!win.read(|v, _| v.is_open()));
}

#[test]
fn desktop_touch_edge_scroll_waits_steps_and_stops_on_cancel() {
    use gpui::{LongPressEvent, TouchPhase};
    let mut app = setup();
    let mut win = app.open_window_with_options(frame(), |w, cx| {
        let mut m = Menu::new();
        for i in 0..40 {
            m.add_item(format!("Row {i}"), || {}, "");
        }
        m.set_available_geometry(Some(Bounds::new(p(0., 0.), size(px(512.), px(180.)))));
        m.popup(p(30., 30.), w, cx);
        m
    });
    win.draw();
    let b = win.read(|v, _| v.surface_bounds().unwrap());
    let contact = point(b.left() + px(30.), b.bottom() - px(8.));
    let gesture = |phase| LongPressEvent {
        phase,
        start_position: contact,
        position: contact,
    };
    win.simulate_event(gesture(TouchPhase::Moved));
    app.advance_clock(std::time::Duration::from_millis(219));
    assert_eq!(win.read(|v, _| v.scroll_position().y), 0.);
    app.advance_clock(std::time::Duration::from_millis(1));
    // 26px rows: one quarter of a row each tick.
    assert_eq!(win.read(|v, _| v.scroll_position().y), 6.5);
    app.advance_clock(std::time::Duration::from_millis(45));
    assert_eq!(win.read(|v, _| v.scroll_position().y), 13.);
    win.simulate_event(gesture(TouchPhase::Cancelled));
    app.advance_clock(std::time::Duration::from_millis(500));
    assert_eq!(win.read(|v, _| v.scroll_position().y), 13.);
}

#[test]
fn native_touch_hold_slides_to_a_row_and_release_chooses_it() {
    use gpui::{Entity, LongPressEvent, TouchEvent, TouchId, TouchPhase, canvas};
    struct HoldSource {
        menu: Entity<Menu>,
    }
    impl Render for HoldSource {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let menu = self.menu.clone();
            div()
                .size_full()
                .child(
                    canvas(
                        |bounds, _, _| bounds,
                        move |_, bounds, w, _| {
                            w.on_mouse_event(move |e: &LongPressEvent, phase, w, cx| {
                                if phase.bubble()
                                    && e.phase == TouchPhase::Started
                                    && bounds.contains(&e.start_position)
                                {
                                    menu.update(cx, |m, cx| {
                                        if m.popup_from_long_press(e, w, cx) {
                                            cx.stop_propagation();
                                        }
                                    });
                                }
                            });
                        },
                    )
                    .size_full(),
                )
                .child(self.menu.clone())
        }
    }
    let mut app = setup();
    let chosen = Rc::new(Cell::new(0));
    let count = chosen.clone();
    let mut win = app.open_window_with_options(frame(), move |_, cx| {
        let menu = cx.new(|_| {
            let mut m = Menu::new();
            m.add_item("First", || {}, "");
            m.add_item("Second", move || count.set(count.get() + 1), "");
            m
        });
        HoldSource { menu }
    });
    let send = |id, phase, position| TouchEvent {
        id: TouchId(id),
        phase,
        position,
        ..Default::default()
    };
    win.draw();
    win.simulate_event(send(1, TouchPhase::Started, p(60., 100.)));
    app.advance_clock(std::time::Duration::from_millis(700));
    app.run_until_parked();
    win.draw();
    assert!(
        win.read(|host, cx| host.menu.read(cx).is_open()),
        "GPUI did not deliver held gesture"
    );
    let bounds = win.read(|host, cx| host.menu.read(cx).surface_bounds().unwrap());
    let second = point(bounds.left() + px(30.), bounds.top() + px(5. + 26. + 13.));
    win.simulate_event(send(1, TouchPhase::Moved, second));
    win.draw();
    assert_eq!(
        win.read(|host, cx| host.menu.read(cx).current_item()),
        Some(1)
    );
    assert_eq!(chosen.get(), 0);
    win.simulate_event(send(1, TouchPhase::Ended, second));
    win.draw();
    assert_eq!(chosen.get(), 1);
    assert!(!win.read(|host, cx| host.menu.read(cx).is_open()));

    // Cancellation of a second native gesture must not choose a row.
    win.simulate_event(send(2, TouchPhase::Started, p(60., 100.)));
    app.advance_clock(std::time::Duration::from_millis(700));
    app.run_until_parked();
    win.draw();
    assert!(win.read(|host, cx| host.menu.read(cx).is_open()));
    win.simulate_event(send(2, TouchPhase::Moved, second));
    win.draw();
    win.simulate_event(send(2, TouchPhase::Cancelled, second));
    win.draw();
    assert_eq!(chosen.get(), 1);
}

#[test]
fn window_menu_inherits_application_and_can_override() {
    use lawn_toolkit::ui::{application::Application, window_menu::WindowMenu};
    struct Root {
        binding: WindowMenu,
    }
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    let mut app = setup();
    let default = Rc::new(RefCell::new(Menu::new()));
    default.borrow_mut().add_item("App default", || {}, "");
    let overr = Rc::new(RefCell::new(Menu::new()));
    overr.borrow_mut().add_item("Window override", || {}, "");
    let d = default.clone();
    app.update(|cx| Application::set_main_menu_model(Some(d), cx));
    let mut w = app.open_window_with_options(frame(), |window, cx| Root {
        binding: WindowMenu::new(window, cx, None),
    });
    assert!(w.read(|root, _| Rc::ptr_eq(root.binding.model(), &default)));
    assert!(!w.read(|root, _| root.binding.is_native()));
    w.update(|root, _, cx| root.binding.set_main_menu(Some(overr.clone()), cx).unwrap());
    assert!(w.read(|root, _| Rc::ptr_eq(root.binding.model(), &overr)));
    w.update(|root, _, cx| root.binding.set_main_menu(None, cx).unwrap());
    assert!(w.read(|root, _| Rc::ptr_eq(root.binding.model(), &default)));
}
