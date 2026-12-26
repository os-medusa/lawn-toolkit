// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, TestApp, Window, WindowBounds,
    WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    navigation_stack::{NavigationChanged, NavigationStack},
    text_field::TextField,
    text_field_view::TextFieldView,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct Page {
    field: Entity<TextFieldView>,
    name: String,
}
impl Page {
    fn new(text: &str, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextFieldView::new(TextField::new(""), w, cx));
        Self {
            field,
            name: text.to_owned(),
        }
    }
    fn focus(&self, cx: &gpui::App) -> FocusHandle {
        self.field.read(cx).focus_handle(cx)
    }
    fn text(&self, cx: &gpui::App) -> String {
        self.field.read(cx).field.text().to_owned()
    }
}
impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("page-heading")
                    .role(gpui::Role::Heading)
                    .aria_label(self.name.clone())
                    .child(self.name.clone()),
            )
            .child(self.field.clone())
    }
}
struct Host {
    nav: Entity<NavigationStack>,
    a: Entity<Page>,
    b: Entity<Page>,
    c: Entity<Page>,
    outside: FocusHandle,
}
impl Host {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let a = cx.new(|cx| Page::new("Page A", w, cx));
        let b = cx.new(|cx| Page::new("Page B", w, cx));
        let c = cx.new(|cx| Page::new("Page C", w, cx));
        let nav = cx.new(NavigationStack::new);
        let target = a.read(cx).focus(cx);
        nav.update(cx, |n, cx| n.push(a.clone(), Some(&target), w, cx));
        Self {
            nav,
            a,
            b,
            c,
            outside: cx.focus_handle().tab_stop(true),
        }
    }
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("navigation-host")
            .size_full()
            .flex()
            .flex_col()
            .tab_group()
            .child(
                div()
                    .id("outside")
                    .track_focus(&self.outside)
                    .h(px(30.))
                    .child("Outside"),
            )
            .child(div().flex_1().min_h_0().child(self.nav.clone()))
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(360.), px(180.)),
        ))),
        ..Default::default()
    }
}
fn settle(app: &TestApp, w: &mut gpui::TestAppWindow<Host>) {
    w.draw();
    app.run_until_parked();
    w.draw();
    app.run_until_parked();
}
#[test]
fn navigation_retains_forward_entity_and_draft_and_never_routes_to_unmounted_page() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut w = app.open_window_with_options(frame(), Host::new);
    settle(&app, &mut w);
    let (nav, a, b, c) = w.read(|h, _| (h.nav.clone(), h.a.clone(), h.b.clone(), h.c.clone()));
    let events = Rc::new(RefCell::new(vec![]));
    let observed = events.clone();
    let _sub = app.update(|cx| {
        cx.subscribe(&nav, move |_, e: &NavigationChanged, _| {
            observed.borrow_mut().push(*e)
        })
    });
    w.update(|h, w, cx| h.a.read(cx).focus(cx).focus(w, cx));
    w.simulate_input("draft-A");
    assert_eq!(app.read_entity(&a, |p, cx| p.text(cx)), "draft-A");
    settle(&app, &mut w);
    w.update(|h, w, cx| {
        let target = h.b.read(cx).focus(cx);
        let page = h.b.clone();
        h.nav.update(cx, |n, cx| n.push(page, Some(&target), w, cx));
        assert!(
            !h.a.read(cx).focus(cx).is_focused(w),
            "outgoing focus must be released before render"
        );
    });
    settle(&app, &mut w);
    assert!(w.update(|h, w, cx| h.b.read(cx).focus(cx).is_focused(w)));
    w.simulate_input("draft-B");
    assert_eq!(app.read_entity(&b, |p, cx| p.text(cx)), "draft-B");
    assert_eq!(app.read_entity(&a, |p, cx| p.text(cx)), "draft-A");
    assert_eq!(
        app.read_entity(&nav, |n, cx| n.current(cx).unwrap().entity_id()),
        b.entity_id()
    );
    w.update(|h, w, cx| {
        h.nav.update(cx, |n, cx| n.pop(w, cx));
    });
    settle(&app, &mut w);
    assert!(w.update(|h, w, cx| h.a.read(cx).focus(cx).is_focused(w)));
    assert!(app.read_entity(&nav, |n, cx| n.can_forward(cx)));
    w.update(|h, w, cx| {
        h.nav.update(cx, |n, cx| n.forward(w, cx));
    });
    settle(&app, &mut w);
    assert_eq!(
        app.read_entity(&nav, |n, cx| n.current(cx).unwrap().entity_id()),
        b.entity_id()
    );
    assert!(w.update(|h, w, cx| h.b.read(cx).focus(cx).is_focused(w)));
    assert_eq!(app.read_entity(&b, |p, cx| p.text(cx)), "draft-B");
    w.update(|h, w, cx| {
        h.nav.update(cx, |n, cx| n.pop(w, cx));
    });
    settle(&app, &mut w);
    w.update(|h, w, cx| {
        let page = h.c.clone();
        let target = page.read(cx).focus(cx);
        h.nav.update(cx, |n, cx| n.push(page, Some(&target), w, cx));
    });
    settle(&app, &mut w);
    assert_eq!(
        app.read_entity(&nav, |n, cx| n.current(cx).unwrap().entity_id()),
        c.entity_id()
    );
    assert!(!app.read_entity(&nav, |n, cx| n.can_forward(cx)));
    assert!(w.update(|h, w, cx| h.c.read(cx).focus(cx).is_focused(w)));
    let e = events.borrow().clone();
    assert_eq!(
        e,
        [
            NavigationChanged::Pushed,
            NavigationChanged::Popped,
            NavigationChanged::Forwarded,
            NavigationChanged::Popped,
            NavigationChanged::Pushed
        ]
    );
    assert!(w.update(|h, w, cx| h.nav.update(cx, |n, cx| n.forward(w, cx)).is_none()));
    assert_eq!(*events.borrow(), e);
}

#[test]
fn navigation_rapid_immediate_changes_and_outside_focus_do_not_steal_or_restore_stale_target() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut w = app.open_window_with_options(frame(), Host::new);
    settle(&app, &mut w);
    w.update(|h, w, cx| h.a.read(cx).focus(cx).focus(w, cx));
    settle(&app, &mut w);
    app.update(|cx| cx.set_reduce_motion(true));
    w.update(|h, w, cx| {
        let b = h.b.clone();
        let b_f = b.read(cx).focus(cx);
        let c = h.c.clone();
        let c_f = c.read(cx).focus(cx);
        h.nav.update(cx, |n, cx| {
            n.push(b, Some(&b_f), w, cx);
            n.pop(w, cx);
            n.push(c, Some(&c_f), w, cx);
        });
    });
    settle(&app, &mut w);
    assert!(w.update(|h, w, cx| h.c.read(cx).focus(cx).is_focused(w)));
    w.update(|h, w, cx| h.outside.focus(w, cx));
    w.update(|h, w, cx| {
        h.nav.update(cx, |n, cx| n.pop(w, cx));
    });
    settle(&app, &mut w);
    assert!(
        w.update(|h, w, _| h.outside.is_focused(w)),
        "outside focus stays"
    );
    w.update(|h, w, cx| h.a.read(cx).focus(cx).focus(w, cx));
    settle(&app, &mut w);
    // Invalid preferred target belongs outside the new page, must not steal focus.
    w.update(|h, w, cx| {
        let c = h.c.clone();
        let invalid = h.outside.clone();
        h.nav.update(cx, |n, cx| n.push(c, Some(&invalid), w, cx));
    });
    settle(&app, &mut w);
    assert!(!w.update(|h, w, _| h.outside.is_focused(w)));
    w.update(|h, w, cx| h.nav.update(cx, |n, cx| n.clear(w, cx)));
    settle(&app, &mut w);
    assert!(w.update(|_, w, cx| w.focused(cx).is_none()));
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(100));
        assert_eq!(w.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
}

#[gpui::test]
fn navigation_replaced_page_retains_forward_and_only_current_page_is_accessible(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(ui::init);
    let (host, v) = cx.add_window_view(Host::new);
    v.simulate_accessibility_activation();
    let headings = |v: &mut gpui::VisualTestContext| {
        v.update(|w, cx| w.draw(cx).clear(cx));
        let tree = v.update(|w, _| w.debug_a11y_tree_json().unwrap());
        let json: serde_json::Value = serde_json::from_str(&tree).unwrap();
        json["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|n| n["aria"]["role"] == "Heading")
            .filter_map(|n| n["aria"]["label"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    assert_eq!(headings(v), ["Page A"]);
    v.update(|w, cx| {
        let h = host.read(cx);
        let (nav, b) = (h.nav.clone(), h.b.clone());
        nav.update(cx, |n, cx| n.push(b, None, w, cx));
    });
    assert_eq!(headings(v), ["Page B"]);
    v.update(|w, cx| {
        let nav = host.read(cx).nav.clone();
        nav.update(cx, |n, cx| n.pop(w, cx));
    });
    assert_eq!(headings(v), ["Page A"]);
    v.update(|w, cx| {
        let h = host.read(cx);
        let (nav, c) = (h.nav.clone(), h.c.clone());
        nav.update(cx, |n, cx| {
            n.replace(c, None, w, cx);
            assert!(n.can_forward(cx));
        });
    });
    assert_eq!(headings(v), ["Page C"]);
    v.update(|w, cx| {
        let nav = host.read(cx).nav.clone();
        nav.update(cx, |n, cx| n.forward(w, cx));
    });
    assert_eq!(headings(v), ["Page B"]);
    v.update(|w, cx| {
        let nav = host.read(cx).nav.clone();
        nav.update(cx, |n, cx| n.clear(w, cx));
    });
    assert!(headings(v).is_empty());
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn navigation_immediate_swap_has_no_outgoing_pixels_and_forward_reuses_original() {
    use gpui::{HeadlessAppContext, Rgba};
    use std::sync::Arc;
    struct PaintPage(Rgba);
    impl Render for PaintPage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().bg(self.0)
        }
    }
    struct PaintHost {
        nav: Entity<NavigationStack>,
        next: Entity<PaintPage>,
    }
    impl Render for PaintHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.nav.clone())
        }
    }
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let mut captures = 0;
    for scale in [1., 1.5, 2.] {
        let win = cx
            .open_window(size(px(180.), px(100.)), |w, cx| {
                cx.new(|cx| {
                    let first = cx.new(|_| PaintPage(gpui::rgb(0xe03030)));
                    let next = cx.new(|_| PaintPage(gpui::rgb(0x3060e0)));
                    let nav = cx.new(NavigationStack::new);
                    nav.update(cx, |n, cx| n.push(first, None, w, cx));
                    PaintHost { nav, next }
                })
            })
            .unwrap();
        cx.simulate_window_scale_factor_change(win.into(), scale);
        let capture = |cx: &mut HeadlessAppContext| {
            cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                .unwrap();
            cx.run_until_parked();
            cx.capture_screenshot(win.into()).expect("native GPU page")
        };
        let first = capture(&mut cx);
        win.update(&mut cx, |h, w, cx| {
            let next = h.next.clone();
            h.nav.update(cx, |n, cx| n.push(next, None, w, cx));
        })
        .unwrap();
        let second = capture(&mut cx);
        assert_ne!(first.as_raw(), second.as_raw());
        for pixel in [
            first.get_pixel(first.width() / 2, first.height() / 2),
            second.get_pixel(second.width() / 2, second.height() / 2),
        ] {
            assert_eq!(pixel[3], 255);
        }
        win.update(&mut cx, |h, w, cx| {
            h.nav.update(cx, |n, cx| n.pop(w, cx));
        })
        .unwrap();
        assert_eq!(capture(&mut cx).as_raw(), first.as_raw());
        win.update(&mut cx, |h, w, cx| {
            h.nav.update(cx, |n, cx| n.forward(w, cx));
        })
        .unwrap();
        assert_eq!(capture(&mut cx).as_raw(), second.as_raw());
        captures += 4;
    }
    assert_eq!(captures, 12);
    println!(
        "NavigationStack: {captures} native offscreen captures; Back/Forward exact pixel match"
    );
}
