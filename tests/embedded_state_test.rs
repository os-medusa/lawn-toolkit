// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    embedded_gpu::EmbeddedGpu,
    embedded_host::{EmbeddedHost, NoHost, TextInputState},
    embedded_window::{EmbeddedWindow, FrameError, close_popups},
    frame_client::{FrameClient, FrameClock, FrameControl, Interruption},
    frame_submission::{self, DrawnFrame},
    geometry::{Rect, RectF, SizeF},
    path::Path,
    popup_placement::PopupPlacement,
    subsurface::SubsurfaceState,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
fn size(width: f64, height: f64) -> SizeF {
    SizeF { width, height }
}
fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn fractional_size_request_latch_and_actual_backend_damage() {
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        let requests = Rc::new(Cell::new(0));
        let counter = requests.clone();
        let mut w = EmbeddedWindow::new(1);
        w.on_render_requested = Some(Box::new(move || counter.set(counter.get() + 1)));
        w.set_has_content(true);
        w.set_size(size(101., 51.));
        w.set_scale(scale);
        assert_eq!(requests.get(), 1);
        assert!(w.needs_render());
        assert_eq!(
            (w.pixel_width(), w.pixel_height()),
            ((101. * scale).round() as i32, (51. * scale).round() as i32)
        );
        let (width, height) = (w.pixel_width(), w.pixel_height());
        assert!(w.begin_render(16, |_| {}));
        let stride = width as usize * 4;
        let frame = w
            .finish_render(Some(vec![0; stride * height as usize]), stride, vec![])
            .unwrap();
        assert_eq!(frame.damage, vec![rect(0, 0, width, height)]);
        assert!(!w.needs_render());
        assert!(w.begin_render(32, |_| {}));
        assert!(w.frame().damage.is_empty());
        let changed = vec![rect(5, 5, 10, 10)];
        let frame = w
            .finish_render(
                Some(vec![0; stride * height as usize]),
                stride,
                changed.clone(),
            )
            .unwrap();
        assert_eq!(frame.damage, changed);
        w.invalidate();
        w.invalidate();
        assert_eq!(requests.get(), 2);
        w.set_scale(scale + 0.1);
        assert!(w.frame().pixels.is_none());
        assert_eq!(
            w.finish_render(Some(vec![]), stride, vec![]).unwrap_err(),
            FrameError::WrongStride
        );
    }
}
struct Counter(Rc<RefCell<Vec<u64>>>, Rc<Cell<usize>>);
impl FrameClient for Counter {
    fn tick(&self, ns: u64, control: &FrameControl) {
        self.0.borrow_mut().push(ns);
        control.defer_hover();
    }
    fn interrupt(&self, _: Interruption, control: &FrameControl) {
        self.1.set(self.1.get() + 1);
        control.stop_ticking();
    }
}
#[test]
fn prepare_before_target_size_and_render_once_at_same_timestamp() {
    let mut w = EmbeddedWindow::new(0);
    w.set_size(size(10., 10.));
    w.set_has_content(true);
    let calls = Rc::new(RefCell::new(vec![]));
    let interrupts = Rc::new(Cell::new(0));
    let handle = w.frames.add(Counter(calls.clone(), interrupts.clone()));
    w.start_ticking(&handle);
    w.begin_frame(200, |w| w.set_size(size(10., 20.)));
    assert_eq!(w.pixel_height(), 20);
    assert!(w.begin_render(200, |_| panic!("same frame prepared twice")));
    w.finish_render(None, 0, vec![]).unwrap();
    assert_eq!(*calls.borrow(), [200]);
    assert!(w.needs_render());
    w.begin_frame(250, |_| {});
    w.begin_render(300, |_| {});
    assert_eq!(*calls.borrow(), [200, 250, 300]);
    w.frames.interrupt(Interruption::Input);
    assert_eq!(interrupts.get(), 1);
    assert!(!handle.is_ticking());
    w.frames.tick(301);
    assert_eq!(calls.borrow().len(), 3);
    w.frames.interrupt(Interruption::FingersDown);
    assert_eq!(interrupts.get(), 2);
    drop(handle);
    w.frames.interrupt(Interruption::Deactivated);
    assert_eq!(interrupts.get(), 2);
    let mut clock = FrameClock::default();
    assert_eq!(clock.frame_time(1_000, 100), 1_000);
    assert_eq!(clock.frame_time(1_095, 100), 1_099);
    assert_eq!(clock.frame_time(1_501, 100), 1_501);
}

#[derive(Default)]
struct Host {
    events: Vec<(&'static str, u64)>,
    input: Vec<(Option<TextInputState>, bool)>,
}
impl EmbeddedHost for Host {
    type DragSource = ();
    fn popup_shown(&mut self, w: &EmbeddedWindow) {
        assert!(w.is_shown());
        self.events.push(("shown", w.id()));
    }
    fn popup_repositioned(&mut self, w: &EmbeddedWindow) {
        self.events.push(("reposition", w.id()));
    }
    fn popup_hidden(&mut self, w: &EmbeddedWindow) {
        assert!(!w.is_shown());
        self.events.push(("hidden", w.id()));
    }
    fn activation_requested(&mut self, w: &EmbeddedWindow) {
        self.events.push(("activate", w.id()));
    }
    fn blur_changed(&mut self, w: &EmbeddedWindow) {
        self.events.push(("blur", w.id()));
    }
    fn text_input_changed(&mut self, _: &EmbeddedWindow, v: Option<&TextInputState>, cause: bool) {
        self.input.push((v.cloned(), cause));
    }
}
#[test]
fn host_placement_close_order_blur_and_input_cause_coalescing() {
    let mut h = Host::default();
    let mut w = EmbeddedWindow::new(0);
    w.show(&mut h, size(300., 200.));
    w.activation_requested(&mut h);
    let blur = RectF {
        x: 1.,
        y: 2.,
        width: 100.,
        height: 20.,
    };
    w.set_blur(&mut h, blur, 8.);
    w.set_blur(&mut h, blur, 8.);
    let mut path = Path::new();
    path.add_rect(blur);
    w.set_blur_shape(&mut h, path.clone());
    w.set_blur_shape(&mut h, path);
    let mut text = TextInputState {
        surrounding_text: "some text".into(),
        cursor: 4,
        anchor: 4,
        ..Default::default()
    };
    w.set_text_input(&mut h, Some(text.clone()));
    assert!(h.input.is_empty());
    w.set_keyboard_focus(&mut h, true);
    w.set_text_input(&mut h, Some(text.clone()));
    w.mark_input_method_cause();
    w.set_text_input(&mut h, Some(text.clone()));
    text.cursor += 1;
    w.set_text_input(&mut h, Some(text.clone()));
    w.set_keyboard_focus(&mut h, false);
    assert_eq!(h.input.len(), 3);
    assert!(!h.input[0].1);
    assert!(h.input[1].1);
    assert_eq!(h.input[2], (None, false));
    assert!(!w.start_drag(&mut NoHost, ()));
    let placement = PopupPlacement::default();
    let mut a = EmbeddedWindow::popup(1, 0, placement, true);
    let mut b = EmbeddedWindow::popup(2, 1, placement, true);
    let mut c = EmbeddedWindow::popup(3, 0, placement, true);
    for popup in [&mut a, &mut b, &mut c] {
        popup.show(&mut h, size(20., 20.));
        popup.show(&mut h, size(20., 20.));
    }
    a.resize(&mut h, size(30., 40.));
    b.set_popup_geometry(RectF {
        x: 5.,
        y: 6.,
        width: 40.,
        height: 12.,
    });
    assert_eq!(b.size(), size(40., 12.));
    assert_eq!(b.popup_geometry().x, 5.);
    let closed = Rc::new(RefCell::new(Vec::new()));
    for popup in [&mut a, &mut b, &mut c] {
        let calls = closed.clone();
        let id = popup.id();
        popup.on_close_requested = Some(Box::new(move || calls.borrow_mut().push(id)));
    }
    close_popups(0, &mut [a, b, c], &mut h);
    assert_eq!(*closed.borrow(), [3, 2, 1]);
    assert_eq!(
        h.events,
        [
            ("activate", 0),
            ("blur", 0),
            ("blur", 0),
            ("shown", 1),
            ("shown", 2),
            ("shown", 3),
            ("reposition", 1),
            ("hidden", 3),
            ("hidden", 2),
            ("hidden", 1)
        ]
    );
}
#[test]
fn subsurface_scale_and_submission_metadata_do_not_invent_a_gpu_context() {
    let s = SubsurfaceState {
        geometry: RectF {
            x: 10.,
            y: 20.,
            width: 101.,
            height: 51.,
        },
        ..Default::default()
    };
    assert_eq!(s.target_size(1.5), (152, 77));
    assert_eq!(
        SubsurfaceState {
            buffer_scale: 2.,
            ..s
        }
        .target_size(1.5),
        (202, 102)
    );
    assert!(EmbeddedGpu::create_for_current_context().is_none());
    static HIT: std::sync::Mutex<Option<DrawnFrame>> = std::sync::Mutex::new(None);
    frame_submission::set_frame_drawn_handler(Some(|frame| *HIT.lock().unwrap() = Some(*frame)));
    let frame = DrawnFrame {
        window: 7,
        width: 152,
        height: 77,
        offscreen: true,
    };
    frame_submission::note_frame_drawn(frame);
    frame_submission::set_frame_drawn_handler(None);
    assert_eq!(*HIT.lock().unwrap(), Some(frame));
    frame_submission::set_backdrop_windows_offscreen(false);
    assert!(!frame_submission::backdrop_windows_offscreen());
    frame_submission::set_backdrop_windows_offscreen(true);
}

#[test]
fn external_producer_wait_respects_actual_frame_event_or_wake() {
    use lawn_toolkit::ui::subsurface::FrameWait;
    use std::{sync::Arc, time::Duration};
    let wait = Arc::new(FrameWait::default());
    assert!(!wait.wait_for_frame(Duration::ZERO));
    wait.frame_done();
    assert!(wait.wait_for_frame(Duration::ZERO));
    assert!(wait.wait_for_frame(Duration::ZERO));
    wait.before_submit();
    wait.wake_up();
    assert!(!wait.wait_for_frame(Duration::from_secs(1)));
    let worker = wait.clone();
    let child = std::thread::spawn(move || worker.wait_for_frame(Duration::from_secs(1)));
    wait.frame_done();
    assert!(child.join().unwrap());
}
