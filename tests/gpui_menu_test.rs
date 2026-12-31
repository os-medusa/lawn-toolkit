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
    assert!(window.read(|m, cx| m.is_menu_open(cx)));
    window.draw();
    window.simulate_mouse_up(p(24., 16.), MouseButton::Left);
    window.simulate_keystroke("down");
    window.simulate_keystroke("enter");
    window.draw();
    assert_eq!(window.read(|m, _| m.current_index()), 1);
    assert_eq!(*ns.borrow(), [1]);
    window.simulate_keystroke("f4");
    window.draw();
    assert!(window.read(|m, cx| m.is_menu_open(cx)));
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
    assert!(!window.read(|v, cx| v.is_menu_open(cx)));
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
fn base_window_only_dropdown_fits_flips_and_keeps_integer_gap_at_fractional_scales() {
    use lawn_toolkit::ui::popup_host::{popups_beyond_window, set_popups_beyond_window};
    let mut app = setup();
    app.update(|cx| {
        set_popups_beyond_window(false, cx);
        assert!(!popups_beyond_window(cx));
        // The original attachment is physical left. This must not change
        // when a Base consumer has selected an RTL layout globally.
        gpui_base::LayoutDirection::Rtl.set_global(cx);
    });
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
    for scale in [1., 1.5, 2.] {
        win.simulate_scale_factor_change(scale);
        win.draw();
        let b = win.read(|v, _| v.surface_bounds().unwrap());
        // GPUI lays out on device pixels; at scale 1.5 the two physical
        // edges can quantize an odd logical height to 126 2/3 or 127 1/3.
        // Bound every measured edge/size to one device pixel, not a broad
        // logical tolerance, and verify there is no viewport clipping.
        let device_error =
            |actual: Pixels, expected: f32| (f32::from(actual) - expected).abs() * scale;
        assert!(
            device_error(b.size.width, 252.) <= 1.001,
            "{b:?} at {scale}"
        );
        assert!(
            device_error(b.size.height, 127.) <= 1.001,
            "{b:?} at {scale}"
        );
        assert!(device_error(b.left(), 10.) <= 1.001, "{b:?} at {scale}");
        assert!(device_error(b.bottom(), 389.) <= 1.001, "{b:?} at {scale}"); // flipped above
        assert!(
            b.left() >= px(0.)
                && b.top() >= px(0.)
                && b.right() <= px(512.)
                && b.bottom() <= px(420.)
        );
        win.update(|_, w, cx| {
            assert_eq!(w.scale_factor(), scale);
            assert_eq!(
                w.simulate_next_frame(cx),
                0,
                "stationary dropdown scheduled a frame"
            );
        });
    }
    win.simulate_mouse_down(p(470., 130.), MouseButton::Left);
    assert!(!win.read(|v, _| v.is_open()));
}

#[test]
fn base_window_only_menu_submenu_flips_inside_viewport_and_dismisses_once() {
    use lawn_toolkit::ui::popup_host::set_popups_beyond_window;
    let mut app = setup();
    app.update(|cx| set_popups_beyond_window(false, cx));
    let calls = Rc::new(RefCell::new(Vec::new()));
    let c = calls.clone();
    let mut win = app.open_window_with_options(frame(), move |w, cx| {
        let mut m = Menu::new();
        let submenu = m.add_submenu("File");
        let invoked = c.clone();
        submenu.add_item("Open", move || invoked.borrow_mut().push("choose"), "");
        let closed = c.clone();
        submenu.on_closed = Some(Rc::new(move || closed.borrow_mut().push("submenu")));
        m.on_closed = Some(Rc::new(move || c.borrow_mut().push("root")));
        m.popup(p(490., 30.), w, cx);
        m
    });
    win.draw();
    win.simulate_keystroke("down");
    win.simulate_keystroke("right");
    win.draw();
    let (root, nested) = win.read(|menu, _| {
        (
            menu.surface_bounds().unwrap(),
            menu.submenu(0).unwrap().surface_bounds().unwrap(),
        )
    });
    assert!(root.right() <= px(506.) && nested.left() >= px(6.));
    assert!(nested.right() <= root.right());
    assert!(nested.origin.x < root.origin.x, "{root:?}, {nested:?}");
    win.simulate_keystroke("enter");
    win.draw();
    assert_eq!(*calls.borrow(), ["submenu", "root", "choose"]);
    assert!(!win.read(|m, _| m.is_open()));
    win.update(|_, w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
}

struct RetainedPopupHost {
    popup: gpui::Entity<DropDownPopup>,
    before: FocusHandle,
    unrelated: FocusHandle,
}
impl Render for RetainedPopupHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(
                div()
                    .id("before-popup")
                    .w(px(100.))
                    .h(px(30.))
                    .track_focus(&self.before),
            )
            .child(
                div()
                    .id("unrelated")
                    .w(px(100.))
                    .h(px(30.))
                    .track_focus(&self.unrelated),
            )
            .child(self.popup.clone())
    }
}

#[test]
fn retained_popup_reanchors_idempotently_and_never_steals_unrelated_focus() {
    let mut app = setup();
    let closed = Rc::new(Cell::new(0));
    let counter = closed.clone();
    let mut win = app.open_window_with_options(frame(), |_, cx| {
        let popup = cx.new(|_| {
            let mut popup = DropDownPopup::new();
            popup.set_measure(Some(Rc::new(|_, _| size(px(110.), px(80.)))));
            popup.on_closed = Some(Rc::new(move || counter.set(counter.get() + 1)));
            popup
        });
        RetainedPopupHost {
            popup,
            before: cx.focus_handle(),
            unrelated: cx.focus_handle(),
        }
    });
    win.draw();
    let old = Bounds::new(p(30., 55.), size(px(50.), px(20.)));
    let moved = Bounds::new(p(60., 75.), size(px(50.), px(20.)));
    win.update(|host, w, cx| {
        host.before.focus(w, cx);
        host.popup
            .update(cx, |popup, cx| popup.popup_for(old, 3., w, cx));
    });
    win.draw();
    let first = win.read(|host, cx| host.popup.read(cx).surface_bounds().unwrap());
    let focused = win.update(|_, w, cx| w.focused(cx).unwrap());
    win.update(|host, w, cx| {
        host.popup
            .update(cx, |popup, cx| popup.popup_for(old, 3., w, cx));
        assert!(focused.is_focused(w));
        host.popup
            .update(cx, |popup, cx| popup.popup_for(moved, 3., w, cx));
        assert!(focused.is_focused(w));
    });
    win.draw();
    let second = win.read(|host, cx| host.popup.read(cx).surface_bounds().unwrap());
    assert_ne!(first.origin, second.origin);
    assert_eq!(closed.get(), 0);

    win.update(|host, w, cx| {
        host.unrelated.focus(w, cx);
        host.popup.update(cx, |popup, cx| popup.close(w, cx));
        assert!(host.unrelated.is_focused(w));
        host.popup.update(cx, |popup, cx| popup.close(w, cx));
    });
    win.draw();
    assert_eq!(closed.get(), 1);

    win.update(|host, w, cx| {
        host.before.focus(w, cx);
        host.popup
            .update(cx, |popup, cx| popup.popup_for(old, 3., w, cx));
    });
    win.draw();
    win.update(|host, w, cx| {
        host.popup.update(cx, |popup, cx| popup.close(w, cx));
        assert!(host.before.is_focused(w));
    });
    win.draw();
    assert_eq!(closed.get(), 2);
    win.update(|_, w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
}

#[test]
fn native_popup_constructor_preserves_real_parent_and_transport_options() {
    use gpui::{
        WindowBackgroundAppearance, WindowKind,
        popup::{PopupAnchor, PopupConstraintAdjustment, PopupGravity},
    };
    use lawn_toolkit::ui::popup_host::native_popup_options;
    let mut app = setup();
    let mut win = app.open_window_with_options(frame(), |_, _| gpui::Empty);
    win.update(|_, w, _| {
        let parent = w.window_handle();
        let anchor = Bounds::new(p(42.5, 15.), size(px(1.), px(32.)));
        let dimensions = size(px(240.), px(160.));
        let flags = PopupConstraintAdjustment::SLIDE_X | PopupConstraintAdjustment::FLIP_Y;
        let options = native_popup_options(
            parent, anchor, dimensions, PopupAnchor::BottomRight, PopupGravity::BottomLeft,
            flags, p(0., 6.), false, false,
        );
        let WindowKind::AnchoredPopup(popup) = options.kind else { panic!("native popup role lost") };
        assert_eq!(popup.parent, parent);
        assert_eq!(popup.anchor_rect, anchor);
        assert_eq!(popup.anchor, PopupAnchor::BottomRight);
        assert_eq!(popup.gravity, PopupGravity::BottomLeft);
        assert_eq!(popup.constraint_adjustment, flags);
        assert_eq!(popup.offset, p(0., 6.));
        assert!(!popup.grab && !options.focus && !options.is_resizable && !options.is_minimizable);
        assert_eq!(options.window_background, WindowBackgroundAppearance::Transparent);
        assert!(options.titlebar.is_none());
        assert!(matches!(options.window_bounds, Some(WindowBounds::Windowed(b)) if b.origin == p(0., 0.) && b.size == dimensions));
    });
}

struct ExactPopupProbe {
    use_deferred: bool,
    measured: Rc<Cell<Bounds<Pixels>>>,
}
impl Render for ExactPopupProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use lawn_toolkit::ui::popup_host::deferred_exact_popup;
        let measured = self.measured.clone();
        let body = div()
            .absolute()
            .left(px(12.5))
            .top(px(17.25))
            .w(px(83.5))
            .h(px(45.25))
            .child(div().size_full())
            .on_children_prepainted(move |b, _, _| {
                if let Some(b) = b.first() {
                    measured.set(*b);
                }
            });
        div().size_full().child(if self.use_deferred {
            deferred_exact_popup(body, cx)
        } else {
            body.into_any_element()
        })
    }
}

#[test]
fn already_measured_window_popup_keeps_inline_geometry_at_all_scales() {
    let mut app = setup();
    let mut win = app.open_window_with_options(frame(), |_, _| ExactPopupProbe {
        use_deferred: false,
        measured: Rc::new(Cell::new(Bounds::default())),
    });
    for scale in [1., 1.5, 2.] {
        win.simulate_scale_factor_change(scale);
        win.update(|v, _, cx| {
            v.use_deferred = false;
            cx.notify();
        });
        win.draw();
        let inline = win.read(|v, _| v.measured.get());
        assert!(inline.size.width > px(80.) && inline.size.height > px(40.));
        win.update(|v, _, cx| {
            v.use_deferred = true;
            cx.notify();
        });
        win.draw();
        let deferred = win.read(|v, _| v.measured.get());
        assert_eq!(deferred, inline, "scale {scale}");
        win.update(|_, w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
    }
}

#[test]
fn changing_retained_content_moves_only_popup_focus_and_keeps_original_return_target() {
    let mut app = setup();
    let closed = Rc::new(Cell::new(0));
    let counter = closed.clone();
    let first = app.new_entity(|cx| Content {
        focus: cx.focus_handle(),
        count: 0,
    });
    let second = app.new_entity(|cx| Content {
        focus: cx.focus_handle(),
        count: 0,
    });
    let old = Bounds::new(p(30., 55.), size(px(50.), px(20.)));
    let mut win = app.open_window_with_options(frame(), |_, cx| {
        let popup = cx.new(|cx| {
            let mut popup = DropDownPopup::new();
            popup.set_focusable_content(first.clone(), cx);
            popup.on_closed = Some(Rc::new(move || counter.set(counter.get() + 1)));
            popup
        });
        RetainedPopupHost {
            popup,
            before: cx.focus_handle(),
            unrelated: cx.focus_handle(),
        }
    });
    win.draw();
    win.update(|host, w, cx| {
        host.before.focus(w, cx);
        host.popup
            .update(cx, |popup, cx| popup.popup_for(old, 3., w, cx));
        assert!(first.focus_handle(cx).is_focused(w));
    });
    win.draw();
    win.update(|host, w, cx| {
        host.popup.update(cx, |popup, cx| {
            popup.set_focusable_content(second.clone(), cx);
            popup.popup_for(old, 3., w, cx);
        });
        assert!(second.focus_handle(cx).is_focused(w));
        host.popup.update(cx, |popup, cx| {
            popup.set_focusable_content(second.clone(), cx);
            popup.popup_for(old, 3., w, cx);
        });
        assert!(second.focus_handle(cx).is_focused(w));
    });
    win.draw();
    assert_eq!(closed.get(), 0);
    win.simulate_keystroke("escape");
    assert!(win.read(|host, cx| host.popup.read(cx).is_open()));
    win.draw();
    win.simulate_keystroke("escape");
    assert!(!win.read(|host, cx| host.popup.read(cx).is_open()));
    win.update(|host, w, _| assert!(host.before.is_focused(w)));
    assert_eq!(closed.get(), 1);
}

struct DropdownPositionComparison {
    base: bool,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
impl Render for DropdownPositionComparison {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use lawn_toolkit::ui::popup_host::{PopupAttachment, PopupScope, deferred_popup};
        let bounds = self.bounds.clone();
        let body = div().w(px(252.)).h(px(127.));
        let measured = div()
            .on_children_prepainted(move |children, _, _| {
                if let Some(first) = children.first() {
                    bounds.set(*first);
                }
            })
            .child(body);
        // Same rounded rectangle from the original DropDownPopup:
        // (9.6,391.6,50.2,20.2), gap3.
        let overlay = if self.base {
            deferred_popup(
                measured,
                PopupAttachment::Below(Bounds::new(p(9.6, 391.6), size(px(50.2), px(20.2))), 3.),
                px(0.),
                PopupScope::WindowOnly,
                cx,
            )
        } else {
            gpui::deferred(
                gpui::anchored()
                    .attach(
                        Bounds::new(p(10., 389.), size(px(51.), px(27.))),
                        gpui::Anchor::BottomLeft,
                    )
                    .child(measured),
            )
            .with_priority(2)
            .into_any_element()
        };
        div().size_full().child(overlay)
    }
}

#[test]
fn base_positioner_matches_original_in_window_device_rect_for_flipped_dropdown() {
    let mut app = setup();
    let mut win = app.open_window_with_options(frame(), |_, _| DropdownPositionComparison {
        base: false,
        bounds: Rc::new(Cell::new(Bounds::default())),
    });
    for scale in [1., 1.5, 2.] {
        win.simulate_scale_factor_change(scale);
        win.update(|probe, _, cx| {
            probe.base = false;
            cx.notify();
        });
        win.draw();
        let legacy = win.read(|v, _| v.bounds.get());
        win.update(|probe, _, cx| {
            probe.base = true;
            cx.notify();
        });
        win.draw();
        let base = win.read(|v, _| v.bounds.get());
        let device_rect = |b: Bounds<Pixels>| {
            [b.left(), b.top(), b.right(), b.bottom()]
                .map(|p| (f32::from(p) * scale).round() as i32)
        };
        assert_eq!(
            device_rect(base),
            device_rect(legacy),
            "scale {scale}, base={base:?}, legacy={legacy:?}"
        );
    }
}

#[test]
fn repeated_explicit_open_remeasures_retained_popup_with_same_measure_and_anchor() {
    let mut app = setup();
    let desired = Rc::new(Cell::new(size(px(120.), px(60.))));
    let dimensions = desired.clone();
    let measured = Rc::new(Cell::new(0));
    let measure_calls = measured.clone();
    let closed = Rc::new(Cell::new(0));
    let close_calls = closed.clone();
    let anchor = Bounds::new(p(30., 55.), size(px(50.), px(20.)));
    let mut win = app.open_window_with_options(frame(), |_, cx| {
        let popup = cx.new(|_| {
            let mut popup = DropDownPopup::new();
            popup.set_measure(Some(Rc::new(move |_, _| {
                measure_calls.set(measure_calls.get() + 1);
                dimensions.get()
            })));
            popup.on_closed = Some(Rc::new(move || close_calls.set(close_calls.get() + 1)));
            popup
        });
        RetainedPopupHost {
            popup,
            before: cx.focus_handle(),
            unrelated: cx.focus_handle(),
        }
    });
    win.draw();
    win.update(|host, w, cx| {
        host.before.focus(w, cx);
        host.popup
            .update(cx, |popup, cx| popup.popup_for(anchor, 3., w, cx));
    });
    win.draw();
    assert_eq!(
        win.read(|host, cx| host.popup.read(cx).surface_bounds().unwrap().size),
        size(px(120.), px(60.))
    );
    let before = measured.get();
    let focus = win.update(|_, w, cx| w.focused(cx).unwrap());
    desired.set(size(px(210.), px(95.)));
    // The retained Entity and Rc callback are unchanged. The explicit opening
    // request must still schedule a new measurement without a fake close.
    win.update(|host, w, cx| {
        host.popup
            .update(cx, |popup, cx| popup.popup_for(anchor, 3., w, cx));
        assert!(focus.is_focused(w));
    });
    win.draw();
    assert_eq!(
        win.read(|host, cx| host.popup.read(cx).surface_bounds().unwrap().size),
        size(px(210.), px(95.))
    );
    assert!(measured.get() > before);
    assert_eq!(closed.get(), 0);
    win.update(|_, w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
}

#[test]
fn regression_editable_combo_context_menu_owns_navigation_and_confirmation() {
    let mut app = setup();
    let mut window = app.open_window_with_options(frame(), |w, cx| {
        let mut v = ComboBox::new(vec!["hello".into(), "world".into()]);
        v.set_editable(true, w, cx);
        v
    });
    window.draw();
    window.update(|v, w, cx| {
        v.field().unwrap().focus_handle(cx).focus(w, cx);
    });
    window.draw();
    window.simulate_keystroke("ctrl-a");
    window.simulate_click(p(25., 16.), MouseButton::Right);
    window.draw();
    assert!(window.read(|v, cx| v.field().unwrap().read(cx).context_menu().is_some()));
    window.simulate_keystroke("down");
    window.simulate_keystroke("enter");
    window.draw();
    assert_eq!(window.read(|v, cx| v.edit_text(cx)), "");
    assert!(!window.read(|v, cx| v.is_menu_open(cx)));
    assert!(window.read(|v, cx| v.field().unwrap().read(cx).context_menu().is_none()));
}
