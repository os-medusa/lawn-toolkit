// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    App, AppContext, Context, Entity, IntoElement, MouseButton, ParentElement, Render, Styled,
    TestApp, TestAppWindow, Window, div, point, px,
};
use lawn_toolkit::ui::{
    self,
    button::ButtonClicked,
    navigation_buttons::NavigationButtons,
    round_image_button::RoundImageButton,
    sidebar_divider::{SidebarDivider, SidebarResize},
    theme::Theme,
    window_header::WindowHeader,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
struct Host<T: Render> {
    child: Entity<T>,
}
impl<T: Render> Render for Host<T> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.child.clone())
    }
}
fn host<T: Render>(
    a: &mut TestApp,
    build: impl FnOnce(&mut Context<T>) -> T,
) -> TestAppWindow<Host<T>> {
    a.update(ui::init);
    let mut w = a.open_window(|_, cx| Host {
        child: cx.new(build),
    });
    w.draw();
    w
}
#[test]
fn header_routes_click_and_round_image_cancels_release_outside() {
    let mut app = TestApp::new();
    let mut w = host(&mut app, |cx| NavigationButtons::new(cx));
    let nav = w.read(|h, _| h.child.clone());
    let (back, forward, group) = app.read_entity(&nav, |n, _| {
        (n.back().clone(), n.forward().clone(), n.group().clone())
    });
    let clicks = Rc::new(Cell::new(0));
    let _s = app.update(|cx: &mut App| {
        let count = clicks.clone();
        cx.subscribe(&forward, move |_, _: &ButtonClicked, _| {
            count.set(count.get() + 1)
        })
    });
    w.simulate_click(point(px(39.), px(13.)), MouseButton::Left);
    assert_eq!(clicks.get(), 1);
    app.update_entity(&back, |b, cx| {
        b.set_visible(false);
        cx.notify();
    });
    w.draw();
    assert_eq!(app.read_entity(&group, |g, cx| g.size_hint(cx).width), 26.);
    w.simulate_click(point(px(13.), px(13.)), MouseButton::Left);
    assert_eq!(clicks.get(), 2);
    let mut w = host(&mut app, |_| RoundImageButton::new("search", 32.));
    let b = w.read(|h, _| h.child.clone());
    let _s = app.update(|cx| {
        let count = clicks.clone();
        cx.subscribe(&b, move |_, _: &ButtonClicked, _| {
            count.set(count.get() + 1)
        })
    });
    w.simulate_mouse_down(point(px(16.), px(16.)), MouseButton::Left);
    w.simulate_mouse_move(point(px(80.), px(16.)));
    w.simulate_mouse_up(point(px(80.), px(16.)), MouseButton::Left);
    assert_eq!(clicks.get(), 2);
    w.simulate_click(point(px(16.), px(16.)), MouseButton::Left);
    assert_eq!(clicks.get(), 3);
}
#[test]
fn drag_outside_divider_retains_capture_until_release() {
    let mut app = TestApp::new();
    let mut w = host(&mut app, |_| SidebarDivider::new(140., 400., 190.));
    let entity = w.read(|h, _| h.child.clone());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let _s = app.update(|cx| {
        let seen = seen.clone();
        cx.subscribe(&entity, move |_, e: &SidebarResize, _| {
            seen.borrow_mut().push(*e)
        })
    });
    w.simulate_mouse_down(point(px(4.), px(16.)), MouseButton::Left);
    w.simulate_mouse_move(point(px(105.), px(16.)));
    w.simulate_mouse_up(point(px(105.), px(16.)), MouseButton::Left);
    assert!(seen.borrow().contains(&SidebarResize::Resized(291.)));
    assert_eq!(seen.borrow().last(), Some(&SidebarResize::Finished(291.)));
}
#[test]
fn default_and_dialog_window_header_geometry_and_close_dispatch() {
    let mut a = TestApp::new();
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    let mut w = host(&mut a, move |cx| {
        let mut h = WindowHeader::new(40., cx);
        h.set_on_close_requested(move |_, _| c.set(c.get() + 1));
        h
    });
    let entity = w.read(|h, _| h.child.clone());
    assert_eq!(
        a.read_entity(&entity, |h, _| (h.leading_inset(), h.buttons_top())),
        (93., 9.)
    );
    w.simulate_click(point(px(20.), px(20.)), MouseButton::Left);
    assert_eq!(clicks.get(), 1);
    a.update_entity(&entity, |h, cx| {
        h.set_button_margin(1.5);
        h.set_button_size(16.);
        h.set_buttons_centered(true);
        cx.notify();
    });
    w.draw();
    assert_eq!(
        a.read_entity(&entity, |h, cx| {
            let row = h.row_layout(cx);
            (row.x, row.top, row.size, row.width)
        }),
        (10., 12., 16., 60.)
    );
    a.update(|cx| {
        Theme::set_current(
            Theme {
                colored_window_controls: true,
                ..Theme::dark()
            },
            cx,
        )
    });
    w.draw();
    assert_eq!(
        a.read_entity(&entity, |h, cx| {
            let r = h.row_layout(cx);
            (r.x, r.size, r.spacing)
        }),
        (7., 22., 1.)
    );
    a.update_entity(&entity, |h, cx| {
        h.set_close_only(true, cx);
        cx.notify();
    });
    w.draw();
    assert_eq!(
        a.read_entity(&entity, |h, _| (h.leading_inset(), h.buttons_top())),
        (33., 10.)
    );
    w.simulate_click(point(px(20.), px(20.)), MouseButton::Left);
    assert_eq!(clicks.get(), 2);
}
