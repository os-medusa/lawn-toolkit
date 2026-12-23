// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Context, TestApp, Window, WindowOptions, div, prelude::*};
use lawn_toolkit::ui::{
    frame_client::{FrameClient, FrameClientHandle, FrameClients, FrameControl},
    geometry::RectF,
    subsurface::{Stacking, Subsurface, device_bounds},
};
use std::{cell::Cell, rc::Rc};
struct Ticks(Rc<Cell<u32>>);
impl FrameClient for Ticks {
    fn tick(&self, _: u64, control: &FrameControl) {
        self.0.set(self.0.get() + 1);
        if self.0.get() == 2 {
            control.stop_ticking();
        }
    }
}
struct Root {
    frames: FrameClients,
    handle: FrameClientHandle,
}
impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
#[test]
fn requests_native_gpui_frame_once_for_tick_clients() {
    let mut app = TestApp::new();
    let mut win = app.open_window_with_options(WindowOptions::default(), |_, _| {
        let frames = FrameClients::default();
        let handle = frames.add(Ticks(Rc::new(Cell::new(0))));
        Root { frames, handle }
    });
    win.update(|r, w, _| {
        assert!(!r.frames.request_native_frame(w));
        r.handle.start_ticking();
        assert!(r.frames.request_native_frame(w));
        assert!(!r.frames.request_native_frame(w));
    });
    // TestApp's public draw() does not dispatch native scheduled-frame
    // callbacks. This verifies the request/coalescing API, not presentation.
}

struct RootRendered {
    frames: FrameClients,
    _handle: FrameClientHandle,
}
impl Render for RootRendered {
    fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.frames.tick_for_native_render(w);
        div()
    }
}
#[test]
fn native_render_hooks_tick_active_clients_and_stop() {
    let mut app = TestApp::new();
    let count = Rc::new(Cell::new(0));
    let ticks = count.clone();
    let mut win = app.open_window_with_options(WindowOptions::default(), |_, _| {
        let frames = FrameClients::default();
        let handle = frames.add(Ticks(ticks));
        handle.start_ticking();
        RootRendered {
            frames,
            _handle: handle,
        }
    });
    // Force successive native GPUI draws, with real root Render calls.
    for _ in 0..5 {
        win.update(|_, _, cx| cx.notify());
        win.draw();
    }
    assert_eq!(count.get(), 2);
}
#[test]
fn unavailable_native_backend_and_below_base_are_not_faked() {
    let mut app = TestApp::new();
    struct Empty;
    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    let mut win = app.open_window_with_options(WindowOptions::default(), |_, _| Empty);
    win.update(|_, w, _| {
        assert!(
            Subsurface::create_native(w, Stacking::Below)
                .err()
                .unwrap()
                .to_string()
                .contains("below")
        );
        assert!(
            Subsurface::create_native(w, Stacking::Above).is_err(),
            "TestApp must not pretend it owns a native attachment"
        );
    });
    let b = device_bounds(
        RectF {
            x: 1.5,
            y: 4.4,
            width: 101.,
            height: 51.,
        },
        1.5,
    )
    .unwrap();
    assert_eq!(
        (b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0),
        (2, 7, 152, 77)
    );
}

#[test]
fn actual_gpui_simulated_next_frame_delivers_the_registered_callback() {
    let mut app = TestApp::new();
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let mut win = app.open_window_with_options(WindowOptions::default(), |_, _| {
        let frames = FrameClients::default();
        let handle = frames.add(Ticks(count));
        Root { frames, handle }
    });
    win.update(|r, w, cx| {
        r.handle.start_ticking();
        r.frames.request_native_frame(w);
        // GPUI's public test-only entry point runs the same callback queue
        // as its platform frame callback.
        for _ in 0..4 {
            w.simulate_next_frame(cx);
        }
    });
    assert_eq!(calls.get(), 2);
    assert!(win.read(|r, _| !r.handle.is_ticking()));
}
