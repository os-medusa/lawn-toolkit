#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, MouseButton, TestApp, TestAppWindow, Window, WindowBounds, WindowOptions, div, point,
    prelude::*, px, size,
};
use lawn_toolkit::ui::{
    self,
    geometry::{PointF, RectF},
    scroll_view::{BarPolicy, ScrollView},
};

struct Host {
    view: ScrollView,
    width: f32,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.view
            .element("viewport", div().h(px(1000.)).w(px(self.width)))
    }
}
fn fixture(app: &mut TestApp) -> TestAppWindow<Host> {
    app.update(ui::init);
    let mut window = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(200.), px(100.)),
            ))),
            ..Default::default()
        },
        |_, _| {
            let mut view = ScrollView::new();
            view.set_vertical_bar_padding(40., 4.);
            Host { view, width: 200. }
        },
    );
    window.draw();
    window
}
#[test]
fn viewport_uses_native_handle_offset_and_clamping() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app);
    assert_eq!(
        w.read(|v, _| v.view.scroll_handle().max_offset().y),
        px(900.)
    );
    assert_eq!(w.read(|v, _| v.view.content_size().height), 1000.);
    w.simulate_scroll(point(px(10.), px(20.)), point(px(0.), px(-30.)));
    w.draw();
    assert!(w.read(|v, _| v.view.scroll_position().y) > 0.);
    w.update(|v, _, cx| {
        v.view.ensure_visible(RectF {
            x: 0.,
            y: 945.,
            width: 10.,
            height: 15.,
        });
        cx.notify();
    });
    w.draw();
    assert_eq!(w.read(|v, _| v.view.scroll_position().y), 860.);
    w.update(|v, _, cx| {
        v.view.set_scroll_position(PointF { x: 50., y: 1500. });
        cx.notify();
    });
    w.draw();
    assert_eq!(
        w.read(|v, _| v.view.scroll_position()),
        PointF { x: 0., y: 900. }
    );
}
#[test]
fn overlay_click_pages_and_drag_holds_its_grab_offset() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app);
    w.simulate_mouse_move(point(px(196.), px(87.)));
    w.draw();
    w.simulate_click(point(px(196.), px(87.)), MouseButton::Left);
    w.draw();
    assert_eq!(w.read(|v, _| v.view.scroll_position().y), 100.);
    w.update(|v, _, cx| {
        v.view.set_scroll_position(PointF::default());
        cx.notify();
    });
    w.draw();
    w.simulate_mouse_move(point(px(196.), px(41.)));
    w.simulate_mouse_down(point(px(196.), px(41.)), MouseButton::Left);
    w.draw();
    // Outside the strip in X: GPUI's native pointer capture keeps this drag.
    w.simulate_mouse_move(point(px(120.), px(53.)));
    w.simulate_mouse_up(point(px(120.), px(53.)), MouseButton::Left);
    w.draw();
    assert_eq!(w.read(|v, _| v.view.scroll_position().y), 450.);
}
#[test]
fn always_off_does_not_intercept_clicks() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app);
    w.update(|v, _, cx| {
        v.view.set_vertical_bar_policy(BarPolicy::AlwaysOff);
        cx.notify();
    });
    w.draw();
    w.simulate_click(point(px(196.), px(87.)), MouseButton::Left);
    assert_eq!(w.read(|v, _| v.view.scroll_position().y), 0.);
}

#[test]
fn horizontal_viewport_preserves_intrinsic_content_width() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app);
    w.update(|v, _, cx| {
        v.width = 600.;
        v.view.set_scroll_directions(true, false);
        cx.notify();
    });
    w.draw();
    assert_eq!(
        w.read(|v, _| v.view.scroll_handle().max_offset().x),
        px(400.)
    );
    w.update(|v, _, cx| {
        v.view.set_scroll_position(PointF { x: 301., y: 900. });
        cx.notify();
    });
    w.draw();
    assert_eq!(
        w.read(|v, _| v.view.scroll_position()),
        PointF { x: 301., y: 0. }
    );
}

#[test]
fn regression_hidden_scrollbar_does_not_resume_capture_after_reshow() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app);
    let p = |y| point(px(196.), px(y));
    w.simulate_mouse_move(p(41.));
    w.draw();
    w.simulate_mouse_down(p(41.), MouseButton::Left);
    w.draw();
    w.simulate_mouse_up(p(41.), MouseButton::Right);
    w.simulate_mouse_move(p(53.));
    w.draw();
    assert_eq!(w.read(|v, _| v.view.scroll_position().y), 450.);
    w.update(|v, _, cx| {
        v.view.set_vertical_bar_policy(BarPolicy::AlwaysOff);
        cx.notify();
    });
    w.draw();
    w.simulate_mouse_up(p(53.), MouseButton::Left);
    w.update(|v, _, cx| {
        v.view.set_vertical_bar_policy(BarPolicy::AsNeeded);
        cx.notify();
    });
    w.draw();
    w.simulate_mouse_move(p(65.));
    w.draw();
    assert_eq!(w.read(|v, _| v.view.scroll_position().y), 450.);
}
