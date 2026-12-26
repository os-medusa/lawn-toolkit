// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, TestApp, Window, WindowBounds, WindowOptions, div, point,
    px, size,
};
use lawn_toolkit::ui::{
    self,
    disclosure_section::{DisclosureChanged, DisclosureSection},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

struct PanelContent {
    focus: FocusHandle,
    draws: Rc<Cell<usize>>,
}
impl Render for PanelContent {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.draws.set(self.draws.get() + 1);
        let theme = lawn_toolkit::ui::theme::Theme::current(cx);
        div()
            .id("panel-input")
            .track_focus(&self.focus)
            .role(gpui::Role::Button)
            .aria_label("Advanced option")
            .h(px(30.))
            .w_full()
            .text_color(gpui::Rgba::from(theme.text))
            .text_size(px(theme.font_size() as f32))
            .child("Advanced option")
    }
}
struct Host {
    section: Entity<DisclosureSection>,
    panel: Entity<PanelContent>,
}
impl Host {
    fn new(draws: Rc<Cell<usize>>, cx: &mut Context<Self>) -> Self {
        let panel = cx.new(|cx| PanelContent {
            focus: cx.focus_handle().tab_stop(true),
            draws,
        });
        let section = cx.new(|cx| DisclosureSection::new("Advanced settings", panel.clone(), cx));
        Self { section, panel }
    }
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(10.)).child(self.section.clone())
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(300.), px(200.)),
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
fn disclosure_pointer_and_keyboard_emit_once_and_programmatic_updates_are_silent() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let draws = Rc::new(Cell::new(0));
    let mut w = app.open_window_with_options(frame(), |_, cx| Host::new(draws.clone(), cx));
    let section = w.read(|h, _| h.section.clone());
    let events = Rc::new(RefCell::new(vec![]));
    let observed = events.clone();
    let _sub = app.update(|cx| {
        cx.subscribe(&section, move |_, e: &DisclosureChanged, _| {
            observed.borrow_mut().push(e.0)
        })
    });
    w.draw();
    assert_eq!(draws.get(), 0);
    w.simulate_mouse_down(point(px(20.), px(25.)), MouseButton::Left);
    assert!(events.borrow().is_empty());
    w.simulate_mouse_up(point(px(20.), px(25.)), MouseButton::Left);
    w.draw();
    assert_eq!(events.borrow().as_slice(), &[true]);
    assert!(app.read_entity(&section, |s, _| s.is_open()));
    assert!(draws.get() > 0);
    w.update(|h, w, cx| assert!(h.section.read(cx).trigger_focus_handle().is_focused(w)));
    for (key, expected) in [("space", false), ("enter", true)] {
        let before = events.borrow().len();
        w.simulate_event(down(key));
        assert_eq!(events.borrow().len(), before);
        w.simulate_event(up(key));
        w.draw();
        assert_eq!(events.borrow().len(), before + 1);
        assert_eq!(events.borrow().last(), Some(&expected));
        assert_eq!(app.read_entity(&section, |s, _| s.is_open()), expected);
    }
    w.update(|h, w, cx| h.section.update(cx, |s, cx| s.set_open(false, w, cx)));
    w.draw();
    assert_eq!(events.borrow().as_slice(), &[true, false, true]);
    let count = draws.get();
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(100));
        assert_eq!(w.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
    assert_eq!(draws.get(), count);
    w.update(|h, w, cx| h.section.update(cx, |s, cx| s.set_enabled(false, w, cx)));
    w.draw();
    w.simulate_click(point(px(20.), px(25.)), MouseButton::Left);
    w.simulate_event(down("space"));
    w.simulate_event(up("space"));
    assert_eq!(events.borrow().as_slice(), &[true, false, true]);
    assert!(!app.read_entity(&section, |s, _| s.is_open()));
}

#[test]
fn disclosure_collapse_restores_focus_before_unmounting_content() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut w = app.open_window_with_options(frame(), |_, cx| Host::new(Rc::new(Cell::new(0)), cx));
    w.update(|h, w, cx| h.section.update(cx, |s, cx| s.set_open(true, w, cx)));
    w.draw();
    w.update(|h, w, cx| {
        h.panel.read(cx).focus.clone().focus(w, cx);
        assert!(h.panel.read(cx).focus.is_focused(w));
    });
    w.update(|h, w, cx| h.section.update(cx, |s, cx| s.set_open(false, w, cx)));
    w.draw();
    w.update(|h, w, cx| assert!(h.section.read(cx).trigger_focus_handle().is_focused(w)));
    w.update(|h, w, cx| {
        h.section.update(cx, |s, cx| {
            s.set_open(true, w, cx);
            s.set_enabled(false, w, cx);
        })
    });
    w.draw();
    w.update(|h, w, cx| h.panel.read(cx).focus.clone().focus(w, cx));
    w.update(|h, w, cx| h.section.update(cx, |s, cx| s.set_open(false, w, cx)));
    w.draw();
    assert!(w.update(|_, w, cx| w.focused(cx).is_none()));
}

#[gpui::test]
fn disclosure_actual_accessibility_reports_expanded_and_unmounted_panel(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(ui::init);
    let (host, visual) = cx.add_window_view(|_, cx| Host::new(Rc::new(Cell::new(0)), cx));
    visual.simulate_accessibility_activation();
    for open in [false, true, false] {
        visual.update(|w, cx| {
            let section = host.read(cx).section.clone();
            section.update(cx, |s, cx| s.set_open(open, w, cx));
            w.draw(cx).clear(cx);
        });
        let tree = visual.update(|w, _| w.debug_a11y_tree_json().unwrap());
        let json: serde_json::Value = serde_json::from_str(&tree).unwrap();
        let nodes = json["nodes"].as_object().unwrap();
        let trigger = nodes
            .values()
            .find(|n| n["aria"]["role"] == "Button" && n["aria"]["label"] == "Advanced settings")
            .expect("named trigger");
        assert_eq!(trigger["aria"]["expanded"], open, "{trigger}");
        assert_eq!(nodes.values().any(|n|n["aria"]["role"]=="Region"&&n["aria"]["label"]=="Advanced settings"),open);
        assert_eq!(
            nodes
                .values()
                .any(|n| n["aria"]["role"] == "Button" && n["aria"]["label"] == "Advanced option"),
            open
        );
    }
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn disclosure_actual_offscreen_appearance_at_fractional_scales() {
    use gpui::{HeadlessAppContext, size};
    use lawn_toolkit::ui::theme::Theme;
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let win = cx
        .open_window(size(px(300.), px(200.)), |_, cx| {
            cx.new(|cx| Host::new(Rc::new(Cell::new(0)), cx))
        })
        .unwrap();
    let mut shots = 0;
    for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
        cx.update(|cx| Theme::set_current(theme, cx));
        for scale in [1., 1.5, 2.] {
            cx.simulate_window_scale_factor_change(win.into(), scale);
            let mut closed_pixels = 0;
            for open in [false, true] {
                win.update(&mut cx, |h, w, cx| {
                    h.section.update(cx, |s, cx| s.set_open(open, w, cx))
                })
                .unwrap();
                cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
                let img = cx
                    .capture_screenshot(win.into())
                    .expect("native software GPU capture");
                let background = *img.get_pixel(0, 0);
                let count = img.pixels().filter(|p| **p != background).count();
                if open {
                    assert!(count > closed_pixels);
                } else {
                    assert!(count > 0);
                    closed_pixels = count;
                }
                if let Some(dir) = std::env::var_os("LAWN_DISCLOSURE_SCREENSHOT_DIR") {
                    img.save(
                        std::path::PathBuf::from(dir)
                            .join(format!("disclosure-dark{dark}-open{open}-{scale}.png")),
                    )
                    .unwrap();
                }
                shots += 1;
            }
        }
    }
    assert_eq!(shots, 12);
    println!("DisclosureSection: {shots} native offscreen renders, visible content verified");
}
