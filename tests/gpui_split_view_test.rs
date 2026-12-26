// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Axis, Bounds, Context, Entity, IntoElement, MouseButton, ParentElement, Render,
    Styled, TestApp, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    split_view::{SplitViewState, horizontal_split, split_panel, vertical_split},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

struct Host {
    state: Entity<SplitViewState>,
    axis: Axis,
    callbacks: Rc<RefCell<Vec<Vec<f32>>>>,
    renders: Rc<Cell<usize>>,
}
impl Host {
    fn new(
        axis: Axis,
        callbacks: Rc<RefCell<Vec<Vec<f32>>>>,
        renders: Rc<Cell<usize>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|_| SplitViewState::default());
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            axis,
            callbacks,
            renders,
        }
    }
}
fn sizes(state: &SplitViewState) -> Vec<f32> {
    state.sizes().iter().map(|s| f32::from(*s)).collect()
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let callbacks = self.callbacks.clone();
        match self.axis {
            Axis::Horizontal => horizontal_split("split"),
            Axis::Vertical => vertical_split("split"),
        }
        .with_state(&self.state)
        .child(
            split_panel()
                .size(px(160.))
                .size_range(px(120.)..px(220.))
                .fixed()
                .child(div().size_full().bg(gpui::rgb(0x455565))),
        )
        .child(
            split_panel()
                .size_range(px(100.)..px(600.))
                .child(div().size_full().bg(gpui::rgb(0x697985))),
        )
        .on_resize(move |s, _, cx| callbacks.borrow_mut().push(sizes(s.read(cx))))
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(400.), px(400.)),
        ))),
        ..Default::default()
    }
}
fn close(a: f32, b: f32) {
    assert!((a - b).abs() <= 2., "{a} vs {b}");
}

#[test]
fn split_native_pointer_capture_clamped_and_fixed_container_resize_both_axes() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut app = TestApp::new();
        app.update(ui::init);
        let callbacks = Rc::new(RefCell::new(vec![]));
        let renders = Rc::new(Cell::new(0));
        let mut w = app.open_window_with_options(frame(), |_, cx| {
            Host::new(axis, callbacks.clone(), renders.clone(), cx)
        });
        w.draw();
        app.run_until_parked();
        w.draw();
        let state = w.read(|h, _| h.state.clone());
        let read = |app: &TestApp| app.read_entity(&state, |s, _| sizes(s));
        let initial = read(&app);
        assert_eq!(initial.len(), 2);
        close(initial[0], 160.);
        close(initial[0] + initial[1], 400.);
        let p = |d| match axis {
            Axis::Horizontal => point(px(d), px(50.)),
            Axis::Vertical => point(px(50.), px(d)),
        };
        w.simulate_mouse_move(p(160.));
        w.draw();
        w.simulate_mouse_down(p(160.), MouseButton::Left);
        w.simulate_mouse_move(p(195.));
        w.draw();
        assert!(app.read_entity(&state, |s, _| s.is_resizing()));
        w.simulate_mouse_move(p(270.));
        w.draw();
        w.simulate_mouse_up(p(270.), MouseButton::Left);
        w.draw();
        app.run_until_parked();
        w.draw();
        let after = read(&app);
        close(after[0], 220.);
        close(after[0] + after[1], 400.);
        assert!(!app.read_entity(&state, |s, _| s.is_resizing()));
        assert_eq!(callbacks.borrow().len(), 1, "{axis:?} completion callback");
        let recorded = callbacks.borrow()[0].clone();
        close(recorded[0], 220.);
        w.simulate_resize(match axis {
            Axis::Horizontal => size(px(500.), px(400.)),
            Axis::Vertical => size(px(400.), px(500.)),
        });
        w.draw();
        app.run_until_parked();
        w.draw();
        let grown = read(&app);
        close(grown[0], 220.);
        close(grown[0] + grown[1], 500.);
        // Application-level keyboard/accessible commands can use the same
        // Base state directly, without an alternate sizing owner.
        w.update(|h, w, cx| {
            h.state
                .update(cx, |s, cx| s.resize_panel(0, px(140.), w, cx))
        });
        w.draw();
        app.run_until_parked();
        w.draw();
        close(read(&app)[0], 140.);
        assert!(!app.read_entity(&state, |s, _| s.is_resizing()));
        let initial_renders = renders.get();
        for _ in 0..4 {
            app.advance_clock(Duration::from_millis(100));
            w.update(|_, w, cx| {
                w.simulate_next_frame(cx);
            });
            app.run_until_parked();
        }
        assert_eq!(
            renders.get(),
            initial_renders,
            "settled split should not redraw"
        );
    }
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn split_actual_offscreen_hover_hairline_at_fractional_scales() {
    use gpui::{HeadlessAppContext, InputEvent as _, MouseMoveEvent};
    use lawn_toolkit::ui::theme::Theme;
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let mut captures = 0;
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let win = cx
            .open_window(size(px(400.), px(400.)), |_, cx| {
                cx.new(|cx| {
                    Host::new(
                        axis,
                        Rc::new(RefCell::new(vec![])),
                        Rc::new(Cell::new(0)),
                        cx,
                    )
                })
            })
            .unwrap();
        for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
            cx.update(|cx| Theme::set_current(theme, cx));
            for scale in [1., 1.5, 2.] {
                cx.simulate_window_scale_factor_change(win.into(), scale);
                cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
                cx.run_until_parked();
                let mut idle = None;
                for hovered in [false, true] {
                    let pos = if hovered {
                        match axis {
                            Axis::Horizontal => point(px(160.), px(50.)),
                            Axis::Vertical => point(px(50.), px(160.)),
                        }
                    } else {
                        point(px(30.), px(30.))
                    };
                    cx.update_window(win.into(), |_, w, cx| {
                        w.dispatch_event(
                            MouseMoveEvent {
                                position: pos,
                                ..Default::default()
                            }
                            .to_platform_input(),
                            cx,
                        );
                        w.draw(cx).clear(cx);
                    })
                    .unwrap();
                    let img = cx
                        .capture_screenshot(win.into())
                        .expect("actual native GPU capture");
                    if let Some(dir) = std::env::var_os("LAWN_SPLIT_SCREENSHOT_DIR") {
                        img.save(std::path::PathBuf::from(dir).join(format!(
                            "split-{axis:?}-dark{dark}-hover{hovered}-{scale}.png"
                        )))
                        .unwrap();
                    }
                    if hovered {
                        assert_ne!(
                            idle.as_ref().unwrap(),
                            img.as_raw(),
                            "hover changes visible seam {axis:?} {scale}"
                        );
                    } else {
                        idle = Some(img.into_raw());
                    }
                    captures += 1;
                }
            }
        }
    }
    assert_eq!(captures, 24);
    println!("Split view: {captures} real offscreen captures; hover changes line in all cases");
}
