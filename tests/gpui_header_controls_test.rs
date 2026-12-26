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

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn header_group_actual_pixels_across_states_and_scales() {
    use gpui::{HeadlessAppContext, size};
    use lawn_toolkit::ui::geometry::SizeF;
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let win = cx
        .open_window(size(px(160.), px(60.)), |_, cx| {
            cx.new(|cx| Host {
                child: cx.new(|cx| NavigationButtons::new(cx)),
            })
        })
        .unwrap();
    let mut count = 0;
    for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
        cx.update(|cx| Theme::set_current(theme, cx));
        for scale in [1., 1.5, 2.] {
            cx.simulate_window_scale_factor_change(win.into(), scale);
            for mode in 0..4 {
                win.update(&mut cx, |host, _, cx| {
                    let nav = host.child.read(cx);
                    let (back, forward, group) = (
                        nav.back().clone(),
                        nav.forward().clone(),
                        nav.group().clone(),
                    );
                    back.update(cx, |b, cx| {
                        b.set_visible(mode != 1);
                        b.set_enabled(mode != 2);
                        b.set_checked(false);
                        cx.notify();
                    });
                    forward.update(cx, |b, cx| {
                        b.set_visible(true);
                        b.set_enabled(true);
                        b.set_checked(mode == 2);
                        cx.notify();
                    });
                    group.update(cx, |g, cx| {
                        g.set_size((mode == 3).then_some(SizeF {
                            width: 80.,
                            height: 32.,
                        }));
                        cx.notify();
                    });
                })
                .unwrap();
                cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
                let image = cx.capture_screenshot(win.into()).unwrap();
                let background = *image.get_pixel(image.width() - 1, image.height() - 1);
                assert!(
                    image.pixels().any(|pixel| *pixel != background),
                    "visible plate missing"
                );
                if let Some(dir) = std::env::var_os("LAWN_HEADER_GROUP_CAPTURE_DIR") {
                    image
                        .save(
                            std::path::PathBuf::from(dir)
                                .join(format!("group-{dark}-{scale}-{mode}.png")),
                        )
                        .unwrap();
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 24);
}

#[gpui::test]
fn header_group_base_semantics_are_passive_and_empty_group_is_absent(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(ui::init);
    let (nav, v) = cx.add_window_view(|_, cx| NavigationButtons::new(cx));
    v.simulate_accessibility_activation();
    let group = v.update(|_, cx| nav.read(cx).group().clone());
    v.update(|w, cx| {
        group.update(cx, |g, cx| {
            g.set_accessibility_label(Some("History controls".into()), cx)
        });
        w.draw(cx).clear(cx);
    });
    let read = |v: &mut gpui::VisualTestContext| {
        let s = v.update(|w, _| w.debug_a11y_tree_json().unwrap());
        serde_json::from_str::<serde_json::Value>(&s).unwrap()
    };
    let t = read(v);
    let nodes = t["nodes"].as_object().unwrap();
    let g = nodes
        .values()
        .find(|n| n["aria"]["label"] == "History controls")
        .expect("named group");
    assert_eq!(g["aria"]["role"], "Group");
    assert!(
        !g["aria"]["on_action"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert_eq!(
        nodes
            .values()
            .filter(|n| n["aria"]["role"] == "Button")
            .count(),
        2
    );
    v.update(|w, cx| {
        let children = group.read(cx).buttons().to_vec();
        for b in children {
            b.update(cx, |b, cx| {
                b.set_visible(false);
                cx.notify();
            });
        }
        w.draw(cx).clear(cx);
    });
    let empty = read(v);
    assert!(
        !empty["nodes"]
            .as_object()
            .unwrap()
            .values()
            .any(|n| n["aria"]["label"] == "History controls")
    );
}
