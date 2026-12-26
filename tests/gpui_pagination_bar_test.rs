// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, Context, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    MouseButton, ParentElement, Render, SharedString, Styled, TestApp, Window, WindowBounds,
    WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    pagination_bar::{PaginationBar, PaginationLabels, PaginationState},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct Host {
    page: usize,
    total: usize,
    disabled: bool,
    accept: bool,
    requests: Rc<RefCell<Vec<usize>>>,
}
impl Host {
    fn new(requests: Rc<RefCell<Vec<usize>>>) -> Self {
        Self {
            page: 1,
            total: 3,
            disabled: false,
            accept: true,
            requests,
        }
    }
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.weak_entity();
        let model = PaginationState::new(self.page, self.total)
            .disabled(self.disabled)
            .on_change(move |page, _, cx| {
                let _ = weak.update(cx, |h, cx| {
                    h.requests.borrow_mut().push(page);
                    if h.accept {
                        h.page = page;
                        cx.notify();
                    }
                });
            });
        let labels = PaginationLabels::new(
            "Страницы",
            "Предыдущая страница",
            "Следующая страница",
            |page, current| {
                SharedString::from(if current {
                    format!("Страница {page}, текущая")
                } else {
                    format!("Страница {page}")
                })
            },
        );
        div()
            .id("page-host")
            .tab_group()
            .on_key_down(|e, w, cx| {
                if e.keystroke.key == "tab"
                    && !e.keystroke.modifiers.control
                    && !e.keystroke.modifiers.alt
                    && !e.keystroke.modifiers.platform
                    && !e.keystroke.modifiers.function
                {
                    if e.keystroke.modifiers.shift {
                        w.focus_prev(cx);
                    } else {
                        w.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            })
            .size_full()
            .p(px(10.))
            .child(PaginationBar::new("pager", model, labels))
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(300.), px(170.)),
        ))),
        ..Default::default()
    }
}
fn down(key: &'static str) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held: false,
        prefer_character_input: false,
    }
}
fn up(key: &'static str) -> KeyUpEvent {
    KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    }
}

#[test]
fn pagination_native_pointer_keyboard_and_focus_preserve_controlled_page_requests() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let requests = Rc::new(RefCell::new(vec![]));
    let mut w = app.open_window_with_options(frame(), |_, _| Host::new(requests.clone()));
    w.draw();
    // Each one-digit chip is 32 logical pixels with the Lawn 6 px gap.
    w.simulate_click(point(px(26.), px(26.)), MouseButton::Left);
    assert!(requests.borrow().is_empty(), "previous boundary");
    w.simulate_mouse_down(point(px(102.), px(26.)), MouseButton::Left);
    assert!(requests.borrow().is_empty());
    w.simulate_mouse_up(point(px(102.), px(26.)), MouseButton::Left);
    w.draw();
    assert_eq!(requests.borrow().as_slice(), &[2]);
    assert_eq!(w.read(|h, _| h.page), 2);
    let focus = w.update(|_, w, cx| w.focused(cx).expect("page chip focus"));
    w.simulate_event(down("enter"));
    w.simulate_event(up("enter"));
    assert_eq!(
        requests.borrow().as_slice(),
        &[2],
        "repeat current is not a request"
    );
    w.draw();
    assert!(
        w.update(|_, w, _| focus.is_focused(w)),
        "focus remains on selected page"
    );
    w.simulate_keystroke("tab");
    w.simulate_event(down("space"));
    assert_eq!(requests.borrow().as_slice(), &[2]);
    w.simulate_event(up("space"));
    w.draw();
    assert_eq!(requests.borrow().as_slice(), &[2, 3]);
    assert_eq!(w.read(|h, _| h.page), 3);
    w.simulate_click(point(px(178.), px(26.)), MouseButton::Left);
    assert_eq!(requests.borrow().as_slice(), &[2, 3], "next boundary");
    w.update(|h, _, cx| {
        h.accept = false;
        cx.notify();
    });
    w.draw();
    w.simulate_click(point(px(26.), px(26.)), MouseButton::Left);
    assert_eq!(requests.borrow().as_slice(), &[2, 3, 2]);
    assert_eq!(w.read(|h, _| h.page), 3, "application can reject request");
    w.update(|h, _, cx| {
        h.disabled = true;
        cx.notify();
    });
    w.draw();
    w.simulate_click(point(px(64.), px(26.)), MouseButton::Left);
    assert_eq!(requests.borrow().as_slice(), &[2, 3, 2]);
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(100));
        assert_eq!(w.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
}

#[gpui::test]
fn pagination_actual_accessibility_labels_and_boundaries(cx: &mut gpui::TestAppContext) {
    cx.update(ui::init);
    let (host, visual) = cx.add_window_view(|_, _| Host::new(Rc::new(RefCell::new(vec![]))));
    visual.simulate_accessibility_activation();
    let read_tree = |visual: &mut gpui::VisualTestContext| {
        visual.update(|w, cx| w.draw(cx).clear(cx));
        let tree = visual.update(|w, _| w.debug_a11y_tree_json().unwrap());
        serde_json::from_str::<serde_json::Value>(&tree).unwrap()
    };
    let t = read_tree(visual);
    let nodes = t["nodes"].as_object().unwrap();
    let named = |name: &str| nodes.values().find(|n| n["aria"]["label"] == name).unwrap();
    assert_eq!(named("Страницы")["aria"]["role"], "Navigation");
    assert_eq!(named("Страница 1, текущая")["aria"]["role"], "Button");
    assert!(
        !named("Предыдущая страница")["aria"]["on_action"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "Click"))
    );
    assert!(
        named("Следующая страница")["aria"]["on_action"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "Click"))
    );
    let old = named("Страница 2")["accesskit_id"].clone();
    host.update(visual, |h, cx| {
        h.page = 2;
        cx.notify();
    });
    let update = read_tree(visual);
    let selected = update["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|n| n["aria"]["label"] == "Страница 2, текущая")
        .unwrap();
    assert_eq!(selected["accesskit_id"], old);
    host.update(visual, |h, cx| {
        h.total = 1;
        cx.notify();
    });
    let single = read_tree(visual);
    assert!(
        !single["nodes"]
            .as_object()
            .unwrap()
            .values()
            .any(|n| n["aria"]["role"] == "Navigation")
    );
}

#[test]
fn pagination_rtl_mirrors_navigation_physical_locations() {
    let mut app = TestApp::new();
    app.update(|cx| {
        ui::init(cx);
        gpui_base::LayoutDirection::Rtl.set_global(cx);
    });
    let requests = Rc::new(RefCell::new(vec![]));
    let mut w = app.open_window_with_options(frame(), |_, _| {
        let mut host = Host::new(requests.clone());
        host.page = 2;
        host
    });
    w.draw();
    // Rightmost is the logical previous destination in a mirrored full-width group.
    w.simulate_click(point(px(274.), px(26.)), MouseButton::Left);
    assert_eq!(requests.borrow().as_slice(), &[1]);
    assert_eq!(w.read(|h, _| h.page), 1);
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn pagination_actual_offscreen_appearance_all_layouts() {
    use gpui::{AppContext, HeadlessAppContext, size};
    use lawn_toolkit::ui::theme::Theme;
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let mut shots = 0;
    for width in [420., 190.] {
        let win = cx
            .open_window(size(px(width), px(180.)), |_, cx| {
                cx.new(|_| {
                    let mut h = Host::new(Rc::new(RefCell::new(vec![])));
                    h.total = 20;
                    h.page = 10;
                    h
                })
            })
            .unwrap();
        for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
            cx.update(|cx| Theme::set_current(theme, cx));
            for rtl in [false, true] {
                cx.update(|cx| {
                    if rtl {
                        gpui_base::LayoutDirection::Rtl
                    } else {
                        gpui_base::LayoutDirection::Ltr
                    }
                    .set_global(cx)
                });
                for scale in [1., 1.5, 2.] {
                    cx.simulate_window_scale_factor_change(win.into(), scale);
                    cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                        .unwrap();
                    let img = cx
                        .capture_screenshot(win.into())
                        .expect("native software GPU render");
                    let bg = *img.get_pixel(0, 0);
                    assert!(img.pixels().any(|p| *p != bg));
                    if let Some(dir) = std::env::var_os("LAWN_PAGINATION_SCREENSHOT_DIR") {
                        img.save(std::path::PathBuf::from(dir).join(format!(
                            "pagination-{width}-dark{dark}-rtl{rtl}-{scale}.png"
                        )))
                        .unwrap();
                    }
                    shots += 1;
                }
            }
        }
    }
    assert_eq!(shots, 24);
    println!(
        "PaginationBar: {shots} native offscreen renders across directions, themes, widths and scales"
    );
}
