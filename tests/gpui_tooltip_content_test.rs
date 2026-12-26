// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Bounds, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, Rgba, StatefulInteractiveElement, Styled, TestApp, Window, WindowBounds, WindowOptions,
    div, point, px, size,
};
use lawn_toolkit::ui::{self, label::Label, theme::Theme, tooltip::TooltipContent};
use std::{cell::Cell, rc::Rc, time::Duration};

// Exact legacy DockTooltip presentation used as a test-only render oracle.
struct LegacyTooltip(String);
impl Render for LegacyTooltip {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(cx).clone();
        div()
            .px(px((theme.large_spacing * 0.75) as f32))
            .py(px((theme.large_spacing * 0.5) as f32))
            .rounded(px(theme.medium_radius as f32))
            .bg(Rgba::from(theme.second_background))
            .child(Label::new(&self.0).element(w, cx))
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Before,
    After,
}
struct HoverHost {
    kind: Kind,
    builds: Rc<Cell<usize>>,
}
impl Render for HoverHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let kind = self.kind;
        let builds = self.builds.clone();
        div().size_full().child(
            div()
                .id("tooltip-target")
                .size(px(50.))
                .bg(gpui::rgb(0x555555))
                .tooltip(move |_, cx| {
                    builds.set(builds.get() + 1);
                    match kind {
                        Kind::Before => cx.new(|_| LegacyTooltip("Files".into())).into(),
                        Kind::After => cx.new(|_| TooltipContent::new("Files")).into(),
                    }
                }),
        )
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(300.), px(130.)),
        ))),
        ..Default::default()
    }
}
fn stock_trace(kind: Kind) -> Vec<(usize, String)> {
    let mut app = TestApp::new();
    app.update(ui::init);
    let builds = Rc::new(Cell::new(0));
    let mut w = app.open_window_with_options(frame(), |_, _| HoverHost {
        kind,
        builds: builds.clone(),
    });
    w.draw();
    let mut trace = vec![];
    let screenshot = |w: &mut gpui::TestAppWindow<HoverHost>| {
        w.draw();
        w.update(|_, w, _| format!("{:?}", w.painted_scene().quads))
    };
    trace.push((builds.get(), screenshot(&mut w)));
    w.simulate_mouse_move(point(px(10.), px(10.)));
    w.draw();
    app.advance_clock(Duration::from_millis(250));
    app.run_until_parked();
    trace.push((builds.get(), screenshot(&mut w)));
    app.advance_clock(Duration::from_millis(260));
    app.run_until_parked();
    trace.push((builds.get(), screenshot(&mut w)));
    assert_eq!((trace[0].0, trace[1].0, trace[2].0), (0, 0, 1));
    w.simulate_mouse_move(point(px(250.), px(100.)));
    w.draw();
    app.advance_clock(Duration::from_millis(600));
    app.run_until_parked();
    trace.push((builds.get(), screenshot(&mut w)));
    assert_eq!(trace[3].0, 1, "leave must not create a second tooltip");
    // Re-enter, then press before the stock show delay can complete:
    // both content types must follow the existing host's cancellation.
    w.simulate_mouse_move(point(px(10.), px(10.)));
    w.draw();
    app.advance_clock(Duration::from_millis(200));
    app.run_until_parked();
    w.simulate_mouse_down(point(px(10.), px(10.)), MouseButton::Left);
    app.advance_clock(Duration::from_millis(500));
    app.run_until_parked();
    trace.push((builds.get(), screenshot(&mut w)));
    assert_eq!(trace[4].0, 1, "press cancels pending tooltip");
    w.simulate_mouse_up(point(px(10.), px(10.)), MouseButton::Left);
    trace
}
#[test]
fn tooltip_content_preserves_stock_gpui_hover_delay_and_cancellation() {
    let before = stock_trace(Kind::Before);
    let after = stock_trace(Kind::After);
    assert_eq!(before, after);
}

#[gpui::test]
fn tooltip_content_adds_one_accessible_tooltip_role(cx: &mut gpui::TestAppContext) {
    cx.update(ui::init);
    let (_, v) = cx.add_window_view(|_, _| TooltipContent::new("Файлы"));
    v.simulate_accessibility_activation();
    v.update(|w, cx| w.draw(cx).clear(cx));
    let tree = v.update(|w, _| w.debug_a11y_tree_json().unwrap());
    let json: serde_json::Value = serde_json::from_str(&tree).unwrap();
    let roles = json["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|n| n["aria"]["role"] == "Tooltip")
        .count();
    assert_eq!(roles, 1, "{tree}");
    let node = json["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|n| n["aria"]["role"] == "Tooltip")
        .unwrap();
    assert_eq!(node["aria"]["label"], "Файлы", "{tree}");
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn tooltip_native_offscreen_matches_original_dock_pixels() {
    use gpui::{AnyView, HeadlessAppContext};
    use std::sync::Arc;
    struct Host {
        content: AnyView,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().p(px(10.)).child(self.content.clone())
        }
    }
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let mut comparisons = 0;
    for label in ["Files", "Файлы", "Long application name"] {
        let before = cx
            .open_window(size(px(300.), px(100.)), |_, cx| {
                let content = cx.new(|_| LegacyTooltip(label.into())).into();
                cx.new(|_| Host { content })
            })
            .unwrap();
        let after = cx
            .open_window(size(px(300.), px(100.)), |_, cx| {
                let content = cx.new(|_| TooltipContent::new(label)).into();
                cx.new(|_| Host { content })
            })
            .unwrap();
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|cx| Theme::set_current(theme, cx));
            for scale in [1., 1.5, 2.] {
                for win in [before.into(), after.into()] {
                    cx.simulate_window_scale_factor_change(win, scale);
                    cx.update_window(win, |_, w, cx| w.draw(cx).clear(cx))
                        .unwrap();
                }
                let a = cx.capture_screenshot(before.into()).unwrap();
                let b = cx.capture_screenshot(after.into()).unwrap();
                assert_eq!(a.dimensions(), b.dimensions());
                assert_eq!(
                    a.as_raw(),
                    b.as_raw(),
                    "visual difference {label} scale{scale}"
                );
                comparisons += 1;
            }
        }
    }
    assert_eq!(comparisons, 18);
    println!("TooltipContent: {comparisons} pixel-identical native renders");
}
