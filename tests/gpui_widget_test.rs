#![cfg(feature = "gpui-test-support")]

use gpui::{
    App, AppContext, Bounds, Context, Entity, IntoElement, MouseButton, ParentElement, Render,
    Styled, TestApp, TestAppWindow, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    button::{Button, ButtonClicked},
    theme::Theme,
};
use std::{cell::Cell, rc::Rc};

struct Host<T: Render + 'static> {
    child: Entity<T>,
}
impl<T: Render + 'static> Render for Host<T> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().w(px(280.)).child(self.child.clone()))
    }
}

fn host<T: Render + 'static>(
    app: &mut TestApp,
    build: impl FnOnce(&mut Window, &mut Context<T>) -> T,
) -> TestAppWindow<Host<T>> {
    app.update(ui::init);
    let mut window = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.), px(0.)),
                size: size(px(300.), px(100.)),
            })),
            ..Default::default()
        },
        |window, cx| Host {
            child: cx.new(|cx| build(window, cx)),
        },
    );
    window.draw();
    window
}

#[test]
fn button_uses_real_gpui_pointer_events_and_respects_disabled_state() {
    let mut app = TestApp::new();
    let mut window = host(&mut app, |_, _| Button::new("Open"));
    let counter = Rc::new(Cell::new(0));
    let entity = window.read(|view, _| view.child.clone());
    let _subscription = app.update(|cx: &mut App| {
        let count = counter.clone();
        cx.subscribe(&entity, move |_, _: &ButtonClicked, _| {
            count.set(count.get() + 1)
        })
    });
    window.simulate_mouse_move(point(px(20.), px(16.)));
    window.draw();
    window.simulate_click(point(px(20.), px(16.)), MouseButton::Left);
    assert_eq!(counter.get(), 1);
    window.draw();
    window.simulate_mouse_down(point(px(20.), px(16.)), MouseButton::Left);
    window.simulate_mouse_move(point(px(220.), px(16.)));
    window.simulate_mouse_up(point(px(220.), px(16.)), MouseButton::Left);
    assert_eq!(counter.get(), 1);
    app.update_entity(&entity, |button, cx| {
        button.set_enabled(false);
        cx.notify();
    });
    window.draw();
    window.simulate_click(point(px(20.), px(16.)), MouseButton::Left);
    assert_eq!(counter.get(), 1);
    app.update(|cx| Theme::set_current(Theme::dark(), cx));
    window.draw();
}

#[test]
fn segmented_control_uses_native_gpui_pointer_events() {
    use lawn_toolkit::ui::segmented_control::{SegmentedControl, Style};
    let mut app = TestApp::new();
    let mut window = host(&mut app, |_, _| {
        SegmentedControl::new(
            vec!["Day".into(), "Week".into(), "Month".into()],
            Style::Segmented,
        )
    });
    let entity = window.read(|view, _| view.child.clone());
    window.simulate_mouse_move(point(px(140.), px(18.)));
    window.draw();
    window.simulate_click(point(px(140.), px(18.)), MouseButton::Left);
    assert_eq!(
        app.read_entity(&entity, |control, _| control.current_index()),
        1
    );
}

#[test]
fn check_box_uses_native_gpui_pointer_events() {
    use lawn_toolkit::ui::check_box::CheckBox;
    let mut app = TestApp::new();
    let mut window = host(&mut app, |_, _| CheckBox::new("Enabled"));
    let entity = window.read(|view, _| view.child.clone());
    assert!(!app.read_entity(&entity, |check, _| check.is_checked()));
    window.simulate_mouse_move(point(px(12.), px(12.)));
    window.draw();
    window.simulate_click(point(px(12.), px(12.)), MouseButton::Left);
    assert!(app.read_entity(&entity, |check, _| check.is_checked()));
    window.draw();
    window.simulate_click(point(px(12.), px(12.)), MouseButton::Left);
    assert!(!app.read_entity(&entity, |check, _| check.is_checked()));
}

#[test]
fn slider_emits_value_through_native_gpui_pointer_events() {
    use lawn_toolkit::ui::slider::Slider;
    let mut app = TestApp::new();
    let value = Rc::new(Cell::new(0.));
    let moved = value.clone();
    let mut window = host(&mut app, |_, _| {
        let mut slider = Slider::new();
        slider.set_range(0., 10.);
        slider.set_step_size(1.);
        slider.set_stepped(true);
        slider.on_moved = Some(Box::new(move |v| moved.set(v)));
        slider
    });
    window.simulate_mouse_move(point(px(140.), px(12.)));
    window.draw();
    window.simulate_click(point(px(140.), px(12.)), MouseButton::Left);
    assert!(value.get() > 0. && value.get() <= 10.);
    window.draw();
    window.simulate_mouse_down(point(px(140.), px(12.)), MouseButton::Left);
    window.simulate_mouse_move(point(px(290.), px(12.)));
    window.simulate_mouse_up(point(px(290.), px(12.)), MouseButton::Left);
    assert_eq!(value.get(), 10.);
    window.draw();
    window.simulate_keystroke("left");
    assert_eq!(value.get(), 9.);
}

#[test]
fn text_field_focus_and_input_use_gpui() {
    use gpui::Focusable;
    use lawn_toolkit::ui::{text_field::TextField, text_field_view::TextFieldView};
    let mut app = TestApp::new();
    let mut window = host(&mut app, |window, cx| {
        TextFieldView::new(TextField::new(""), window, cx)
    });
    let entity = window.read(|view, _| view.child.clone());
    window.update(|_, window, cx| {
        entity.read(cx).focus_handle(cx).focus(window, cx);
    });
    window.draw();
    window.simulate_input("abc");
    assert_eq!(
        app.read_entity(&entity, |v, _| v.field.text().to_owned()),
        "abc"
    );
}

#[test]
fn busy_indicator_renders_refresh_glyph_and_tracks_native_frame_clock() {
    use lawn_toolkit::ui::progress::BusyIndicator;
    use std::time::Duration;
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut window = app.open_window(|_, _| BusyIndicator::new());
    window.draw();
    assert_eq!(window.read(|busy, _| busy.angle()), 0.);
    app.advance_clock(Duration::from_millis(250));
    window.update(|_, w, cx| {
        w.simulate_next_frame(cx);
    });
    window.draw();
    assert!((window.read(|busy, _| busy.angle()) - 90.).abs() < 0.01);
    window.update(|busy, _, cx| {
        busy.set_running(false);
        cx.notify();
    });
    window.draw();
    app.advance_clock(Duration::from_millis(250));
    window.update(|_, w, cx| {
        w.simulate_next_frame(cx);
    });
    window.draw();
    assert!((window.read(|busy, _| busy.angle()) - 90.).abs() < 0.01);
}

#[test]
fn regression_slider_preserves_primary_drag_and_cancels_when_disabled() {
    use lawn_toolkit::ui::slider::Slider;
    let mut app = TestApp::new();
    let mut window = host(&mut app, |_, _| Slider::new());
    let entity = window.read(|host, _| host.child.clone());
    let point_at = |x| point(px(x), px(12.));
    window.simulate_mouse_move(point_at(50.));
    window.draw();
    window.simulate_mouse_down(point_at(50.), MouseButton::Left);
    assert!(app.read_entity(&entity, |s, _| s.is_pressed()));
    window.simulate_mouse_up(point_at(50.), MouseButton::Right);
    assert!(app.read_entity(&entity, |s, _| s.is_pressed()));
    window.simulate_mouse_move(point_at(160.));
    let value = app.read_entity(&entity, |s, _| s.value());
    assert!(value > 0.5);
    app.update_entity(&entity, |s, cx| {
        s.set_enabled(false);
        cx.notify();
    });
    window.draw();
    assert!(!app.read_entity(&entity, |s, _| s.is_pressed()));
    window.simulate_mouse_move(point_at(20.));
    window.simulate_mouse_up(point_at(20.), MouseButton::Left);
    assert_eq!(app.read_entity(&entity, |s, _| s.value()), value);
}
