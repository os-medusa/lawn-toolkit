// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Bounds, Context, Entity, IntoElement, MouseButton, ParentElement, Render, Styled,
    TestApp, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    color_palette::{ColorPalette, ColorSelected, PaletteColor},
    geometry::Color,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

fn colors() -> Vec<PaletteColor> {
    vec![
        PaletteColor::new("Blue", Color::rgb(0x2670ff)),
        PaletteColor::new("Unavailable", Color::rgb(0x35bf56)).enabled(false),
        PaletteColor::new("Transparent red", Color::from_argb(0x80ff0000)),
        PaletteColor::new("White", Color::rgb(0xffffff)),
    ]
}
struct Host {
    palette: Entity<ColorPalette>,
}
impl Host {
    fn new(cx: &mut Context<Self>) -> Self {
        let palette = cx.new(|cx| ColorPalette::new("Accent color", colors(), cx));
        palette.update(cx, |p, cx| {
            p.set_selected(Some(0), cx);
        });
        Self { palette }
    }
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(10.)).child(self.palette.clone())
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(300.), px(110.)),
        ))),
        ..Default::default()
    }
}
#[test]
fn palette_native_pointer_arrows_skip_disabled_wrap_rtl_and_emit_exact_color_once() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut w = app.open_window_with_options(frame(), |_, cx| Host::new(cx));
    w.draw();
    let palette = w.read(|h, _| h.palette.clone());
    let events = Rc::new(RefCell::new(vec![]));
    let log = events.clone();
    let _sub = app.update(|cx| {
        cx.subscribe(&palette, move |_, event: &ColorSelected, _| {
            log.borrow_mut().push(*event)
        })
    });
    w.simulate_click(point(px(27.), px(27.)), MouseButton::Left);
    assert!(events.borrow().is_empty(), "click current color is silent");
    w.simulate_keystroke("right");
    w.draw();
    assert_eq!(
        events.borrow().as_slice(),
        &[ColorSelected {
            index: 2,
            color: Color::from_argb(0x80ff0000)
        }]
    );
    w.simulate_keystroke("space");
    w.simulate_keystroke("enter");
    w.draw();
    assert_eq!(
        events.borrow().len(),
        1,
        "already selected color remains silent"
    );
    w.simulate_keystroke("right");
    w.draw();
    assert_eq!(app.read_entity(&palette, |p, _| p.selected()), Some(3));
    w.simulate_keystroke("right");
    w.draw();
    assert_eq!(app.read_entity(&palette, |p, _| p.selected()), Some(0));
    w.simulate_keystroke("left");
    w.draw();
    assert_eq!(app.read_entity(&palette, |p, _| p.selected()), Some(3));
    app.update(|cx| gpui_base::LayoutDirection::Rtl.set_global(cx));
    w.draw();
    w.simulate_keystroke("left");
    w.draw();
    assert_eq!(app.read_entity(&palette, |p, _| p.selected()), Some(0));
    w.simulate_keystroke("left");
    w.draw();
    assert_eq!(app.read_entity(&palette, |p, _| p.selected()), Some(2));
    assert_eq!(
        events.borrow().iter().map(|e| e.index).collect::<Vec<_>>(),
        [2, 3, 0, 3, 0, 2]
    );
    app.update(|cx| gpui_base::LayoutDirection::Ltr.set_global(cx));
    w.draw();
    let n = events.borrow().len();
    w.simulate_click(point(px(67.), px(27.)), MouseButton::Left);
    assert_eq!(events.borrow().len(), n, "disabled entry");
    assert!(app.update_entity(&palette, |p, cx| p.set_selected(Some(0), cx)));
    assert!(!app.update_entity(&palette, |p, cx| p.set_selected(Some(999), cx)));
    w.draw();
    assert_eq!(events.borrow().len(), n);
    w.simulate_mouse_down(point(px(107.), px(27.)), MouseButton::Left);
    assert_eq!(events.borrow().len(), n);
    w.simulate_mouse_up(point(px(107.), px(27.)), MouseButton::Left);
    w.draw();
    assert_eq!(
        events.borrow().last(),
        Some(&ColorSelected {
            index: 2,
            color: Color::from_argb(0x80ff0000)
        })
    );
    assert_eq!(events.borrow().len(), n + 1);
    w.update(|h, w, cx| h.palette.update(cx, |p, cx| p.set_enabled(false, w, cx)));
    w.draw();
    assert!(w.update(|_, w, cx| w.focused(cx).is_none()));
    w.simulate_click(point(px(27.), px(27.)), MouseButton::Left);
    assert_eq!(events.borrow().len(), n + 1);
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(100));
        assert_eq!(w.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
}
#[gpui::test]
fn palette_actual_accessibility_reports_radio_group_current_and_disabled(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(ui::init);
    let (host, v) = cx.add_window_view(|_, cx| Host::new(cx));
    v.simulate_accessibility_activation();
    for selected in [0, 2] {
        v.update(|w, cx| {
            let palette = host.read(cx).palette.clone();
            palette.update(cx, |p, cx| p.set_selected(Some(selected), cx));
            w.draw(cx).clear(cx);
        });
        let s = v.update(|w, _| w.debug_a11y_tree_json().unwrap());
        let tree: serde_json::Value = serde_json::from_str(&s).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(
            nodes
                .values()
                .any(|n| n["aria"]["role"] == "RadioGroup" && n["aria"]["label"] == "Accent color")
        );
        let radios = nodes
            .values()
            .filter(|n| n["aria"]["role"] == "RadioButton")
            .collect::<Vec<_>>();
        assert_eq!(radios.len(), 4);
        let chosen = radios
            .iter()
            .filter(|n| n["aria"]["selected"] == true)
            .collect::<Vec<_>>();
        assert_eq!(chosen.len(), 1, "{s}");
        assert_eq!(
            chosen[0]["aria"]["label"],
            if selected == 0 {
                "Blue (#2670FF)"
            } else {
                "Transparent red (#FF000080)"
            }
        );
        let disabled = radios
            .iter()
            .find(|n| n["aria"]["label"] == "Unavailable (#35BF56)")
            .unwrap();
        assert!(
            !disabled["aria"]["on_action"]
                .as_array()
                .is_some_and(|actions| actions.iter().any(|a| a == "Click"))
        );
    }
}
#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn palette_real_offscreen_alpha_and_selected_ring_at_all_scales() {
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
        .open_window(size(px(300.), px(110.)), |_, cx| cx.new(Host::new))
        .unwrap();
    let mut count = 0;
    for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
        cx.update(|cx| Theme::set_current(theme, cx));
        for scale in [1., 1.5, 2.] {
            cx.simulate_window_scale_factor_change(win.into(), scale);
            cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                .unwrap();
            let img = cx.capture_screenshot(win.into()).unwrap();
            let p = |x: f32, y: f32| {
                *img.get_pixel((x * scale).round() as u32, (y * scale).round() as u32)
            };
            let a = p(100., 22.);
            let b = p(108., 22.);
            assert!(a[0] > a[1] && b[0] > b[1], "red alpha sample {a:?} {b:?}");
            assert_ne!(a, b, "checker contrast survives alpha");
            if let Some(dir) = std::env::var_os("LAWN_PALETTE_SCREENSHOT_DIR") {
                img.save(
                    std::path::PathBuf::from(dir).join(format!("palette-dark{dark}-{scale}.png")),
                )
                .unwrap();
            }
            count += 1;
        }
    }
    assert_eq!(count, 6);
    println!("ColorPalette: {count} native offscreen renders; alpha checker verified");
}
