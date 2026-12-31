//! Source scenarios: tests/window_tab_bar_test.cpp, driven through real GPUI events.
#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, MouseButton, Pixels, Point, Subscription, TestApp, TestAppWindow, WindowBounds,
    WindowOptions, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    geometry::PointF,
    window_tab_bar::{WindowTabBar, WindowTabEvent as E},
};
use std::{cell::RefCell, rc::Rc, time::Duration};
fn pt(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}
struct Host {
    app: TestApp,
    w: TestAppWindow<WindowTabBar>,
    events: Rc<RefCell<Vec<E>>>,
    _sub: Subscription,
}
impl Host {
    fn new(width: f32, tabs: usize) -> Self {
        let mut app = TestApp::new();
        app.update(ui::init);
        let mut w = app.open_window_with_options(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: pt(0., 0.),
                    size: size(px(width), px(100.)),
                })),
                ..Default::default()
            },
            |_, _| {
                let mut b = WindowTabBar::new();
                for i in 0..tabs {
                    b.insert_tab(i as i32, format!("Tab {i}"));
                }
                b
            },
        );
        let events = Rc::new(RefCell::new(Vec::new()));
        let seen = events.clone();
        let root = w.root();
        let sub = app.update(|cx| {
            cx.subscribe(&root, move |_, ev: &E, _| {
                seen.borrow_mut().push(ev.clone())
            })
        });
        w.draw();
        Self {
            app,
            w,
            events,
            _sub: sub,
        }
    }
    fn settled(&mut self) {
        // The test platform has no compositor frame loop. Deliver GPUI's
        // scheduled frame callbacks, exactly as its real frame loop does.
        self.w.draw();
        for _ in 0..12 {
            self.app.update(|cx| {
                cx.background_executor()
                    .advance_clock(Duration::from_millis(17))
            });
            self.w.update(|_, window, cx| {
                window.simulate_next_frame(cx);
            });
            self.w.draw();
        }
    }
    fn click(&mut self, x: f32, y: f32, button: MouseButton) {
        self.w.simulate_mouse_move(pt(x, y));
        self.w.draw();
        self.w.simulate_click(pt(x, y), button);
        self.w.draw();
    }
}
#[test]
fn releases_report_selection_close_context_without_mutating_documents() {
    let mut h = Host::new(660., 3);
    h.click(330., 15., MouseButton::Left);
    assert_eq!(h.w.read(|b, _| b.current_index()), 1);
    h.click(550., 15., MouseButton::Middle);
    h.click(100., 15., MouseButton::Right);
    h.click(236., 15., MouseButton::Left);
    assert_eq!(
        &*h.events.borrow(),
        &[
            E::CurrentChanged(1),
            E::CloseRequested(2),
            E::ContextMenuRequested(0, PointF { x: 100., y: 15. }),
            E::CloseRequested(1)
        ]
    );
    assert_eq!(h.w.read(|b, _| b.count()), 3);
}
#[test]
fn reorder_glide_then_model_move_and_external_detach() {
    let mut h = Host::new(660., 3);
    h.w.simulate_mouse_move(pt(100., 15.));
    h.w.draw();
    h.w.simulate_mouse_down(pt(100., 15.), MouseButton::Left);
    h.w.simulate_mouse_move(pt(130., 15.));
    h.w.simulate_mouse_move(pt(350., 15.));
    h.settled();
    assert!((h.w.read(|b, _| b.tab_rect(1).x)).abs() < 0.5);
    h.w.simulate_mouse_up(pt(350., 15.), MouseButton::Left);
    assert_eq!(h.events.borrow().last(), Some(&E::MoveRequested(0, 1)));
    h.w.update(|b, _, cx| {
        b.move_tab(0, 1);
        cx.notify();
    });
    h.settled();
    assert_eq!(h.w.read(|b, _| b.tab_title(1).to_owned()), "Tab 0");
    assert!((h.w.read(|b, _| b.tab_rect(1).x) - 220.).abs() < 0.5);
    h.w.simulate_mouse_move(pt(300., 15.));
    h.w.draw();
    h.w.simulate_mouse_down(pt(300., 15.), MouseButton::Left);
    h.w.simulate_mouse_move(pt(320., 15.));
    h.w.simulate_mouse_move(pt(320., 70.));
    h.settled();
    assert_eq!(
        h.events.borrow().last(),
        Some(&E::DetachRequested(1, PointF { x: 320., y: 70. }))
    );
    assert_eq!(h.w.read(|b, _| b.track_width()), 440.);
    h.w.simulate_mouse_up(pt(320., 70.), MouseButton::Left);
    h.settled();
    assert_eq!(h.w.read(|b, _| b.track_width()), 660.);
}
#[test]
fn native_rename_follows_its_tab_and_escape_cancels() {
    let mut h = Host::new(660., 3);
    h.w.update(|b, _, cx| {
        b.start_rename(1);
        cx.notify();
    });
    h.w.draw();
    h.w.update(|b, _, cx| {
        b.remove_tab(0);
        cx.notify();
    });
    h.w.draw();
    h.w.simulate_input("logs");
    h.w.simulate_keystroke("enter");
    assert_eq!(
        h.events.borrow().last(),
        Some(&E::RenameRequested(0, "logs".into()))
    );
    h.w.update(|b, _, cx| {
        b.start_rename(1);
        cx.notify();
    });
    h.w.draw();
    h.w.simulate_input("cancel");
    h.w.simulate_keystroke("escape");
    h.w.draw();
    h.w.simulate_keystroke("enter");
    assert_eq!(h.events.borrow().len(), 1);
}
#[test]
fn incoming_tab_makes_room_and_wheel_scrolls_crowded_strip() {
    let mut h = Host::new(900., 2);
    h.w.update(|b, _, cx| {
        b.begin_incoming("Other".into(), 230.);
        cx.notify();
    });
    h.settled();
    assert_eq!(h.w.read(|b, _| b.incoming_index()), Some(1));
    assert_eq!(h.w.read(|b, _| b.tab_rect(1).x), 440.);
    h.w.update(|b, _, cx| {
        b.end_incoming(true);
        b.insert_tab(1, "Other".into());
        cx.notify();
    });
    h.settled();
    assert_eq!(h.w.read(|b, _| b.tab_rect(1).x), 220.);
    let mut h = Host::new(300., 5);
    h.w.update(|b, _, cx| {
        b.set_current_index(4);
        cx.notify();
    });
    h.w.draw();
    assert_eq!(h.w.read(|b, _| b.tab_rect(4).right()), 300.);
    h.w.simulate_mouse_move(pt(150., 15.));
    h.w.draw();
    h.w.simulate_scroll(pt(150., 15.), pt(0., 1000.));
    assert_eq!(h.w.read(|b, _| b.tab_rect(0).x), 0.);
}
#[test]
fn lone_tab_stays_put_but_can_still_detach() {
    let mut h = Host::new(660., 1);
    h.w.update(|b, _, cx| {
        b.set_lone_tab_draggable(false);
        cx.notify();
    });
    h.w.draw();
    h.w.simulate_mouse_move(pt(100., 15.));
    h.w.draw();
    h.w.simulate_mouse_down(pt(100., 15.), MouseButton::Left);
    h.w.simulate_mouse_move(pt(300., 15.));
    h.settled();
    assert_eq!(h.w.read(|b, _| b.tab_rect(0).x), 0.);
    h.w.simulate_mouse_move(pt(300., 70.));
    h.w.simulate_mouse_up(pt(300., 70.), MouseButton::Left);
    assert_eq!(
        &*h.events.borrow(),
        &[E::DetachRequested(0, PointF { x: 300., y: 70. })]
    );
}

#[test]
fn regression_native_tab_drag_only_ends_with_its_original_button() {
    let mut h = Host::new(660., 3);
    h.w.simulate_mouse_move(pt(100., 15.));
    h.w.draw();
    h.w.simulate_mouse_down(pt(100., 15.), MouseButton::Left);
    h.w.simulate_mouse_move(pt(350., 15.));
    h.w.simulate_mouse_down(pt(350., 15.), MouseButton::Right);
    h.w.simulate_mouse_up(pt(350., 15.), MouseButton::Right);
    assert!(h.events.borrow().is_empty());
    h.w.simulate_mouse_up(pt(350., 15.), MouseButton::Left);
    assert_eq!(&*h.events.borrow(), &[E::MoveRequested(0, 1)]);
}
