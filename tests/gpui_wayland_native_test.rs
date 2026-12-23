// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(all(
    target_os = "linux",
    feature = "gpui-test-support",
    feature = "wayland-extensions"
))]
use gpui::{
    AppContext, Bounds, Context, Empty, EntityInputHandler, FileDragPaths, FocusHandle,
    IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseMoveEvent,
    Pixels, Point, Render, TestApp, UTF16Selection, Window, canvas, div, point, prelude::*, px,
};
use lawn_toolkit::{
    ui::{
        clipboard::{ClipboardError, MimeData, TEXT_TYPES},
        event::{KeyEvent, SHIFT_MODIFIER},
        keys,
    },
    wayland::{
        data_device::DataDevice, keyboard::Keyboard, primary_selection::PrimarySelection,
        text_input::TextInput, wayland_window::WindowStates,
    },
};
use std::{cell::RefCell, ops::Range, path::PathBuf, rc::Rc};
#[test]
fn seat_clipboard_modes_stay_independent_and_reads_use_the_native_item() {
    let mut app = TestApp::new();
    let clip = DataDevice::new();
    let primary = PrimarySelection::new();
    app.update(|cx| {
        clip.set_selection("Скопировано", cx).unwrap();
        let mut d = MimeData::default();
        d.set_text("選択");
        primary.set(&d, cx).unwrap();
        let mut unsupported = MimeData::default();
        unsupported.set_data("application/x-lawn-private", b"raw".as_slice());
        assert!(matches!(
            clip.set(&unsupported, cx),
            Err(ClipboardError::UnsupportedMime(_))
        ));
    });
    // Change the underlying item without using either adapter. No shadow copy.
    app.update(|cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("Updated".into())));
    let tasks = app.update(|cx| {
        let aliases: Vec<_> = TEXT_TYPES.iter().map(|m| clip.request(m, cx)).collect();
        (
            clip.request_selection(cx),
            primary.request(TEXT_TYPES[0], cx),
            aliases,
            clip.request("application/x-lawn-private", cx),
        )
    });
    let result = Rc::new(RefCell::new(false));
    let done = result.clone();
    app.spawn(move |_| async move {
        let (text, primary, aliases, missing) = tasks;
        assert_eq!(text.await.unwrap(), "Updated");
        assert_eq!(primary.await.unwrap(), Some("選択".as_bytes().to_vec()));
        for alias in aliases {
            assert_eq!(alias.await.unwrap(), Some(b"Updated".to_vec()));
        }
        assert_eq!(missing.await.unwrap(), None);
        *done.borrow_mut() = true;
    })
    .detach();
    app.run_until_parked();
    assert!(*result.borrow());
    app.update(|cx| clip.clear(cx).unwrap());
    assert!(app.read_from_clipboard().unwrap().entries.is_empty());
    assert_eq!(
        app.update(|cx| cx.read_from_primary().unwrap().text()),
        Some("選択".into())
    );
}

struct FileDragView {
    files: FileDragPaths,
    dropped: Rc<RefCell<Vec<(PathBuf, bool)>>>,
}
impl Render for FileDragView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let dropped = self.dropped.clone();
        DataDevice::file_drag(
            div().id("drag").size_full(),
            self.files.clone(),
            |_, _, _, cx| cx.new(|_| Empty),
        )
        .on_drop(move |paths: &FileDragPaths, _, _| {
            *dropped.borrow_mut() = paths.entries().to_vec()
        })
    }
}
#[test]
fn file_drag_uses_the_gpui_gesture_and_typed_local_drop() {
    let mut app = TestApp::new();
    let dropped = Rc::new(RefCell::new(vec![]));
    let observed = dropped.clone();
    let path = std::env::current_dir().unwrap().join("dir with space");
    let expected = path.clone();
    let mut window = app.open_window(move |_, _| FileDragView {
        files: FileDragPaths::new([(PathBuf::from("dir with space"), true)]),
        dropped: observed,
    });
    window.draw();
    window.simulate_mouse_down(point(px(10.), px(10.)), MouseButton::Left);
    window.simulate_event(MouseMoveEvent {
        position: point(px(40.), px(30.)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
    assert!(app.read(DataDevice::has_active_drag));
    window.draw();
    window.simulate_mouse_up(point(px(40.), px(30.)), MouseButton::Left);
    window.draw();
    assert!(!app.read(DataDevice::has_active_drag));
    assert_eq!(*dropped.borrow(), [(expected, true)]);
}

struct InputProbe {
    focus: FocusHandle,
    text: String,
    pressed: Vec<KeyEvent>,
    released: Vec<KeyEvent>,
}
impl Render for InputProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let focus = self.focus.clone();
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|s, e: &KeyDownEvent, _, _| s.pressed.push(Keyboard::key_press(e))),
            )
            .on_key_up(
                cx.listener(|s, e: &KeyUpEvent, _, _| s.released.push(Keyboard::key_release(e))),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, w, cx| TextInput::bind(w, cx, &focus, bounds, entity),
                )
                .size_full(),
            )
    }
}
impl EntityInputHandler for InputProbe {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        String::from_utf16(self.text.encode_utf16().collect::<Vec<_>>().get(range)?).ok()
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let n = self.text.encode_utf16().count();
        Some(UTF16Selection {
            range: n..n,
            reversed: false,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text.push_str(text);
        TextInput::text_changed(w, &self.focus);
        TextInput::selection_changed(w, &self.focus);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
#[test]
fn key_repeat_and_focus_gated_text_input_use_the_native_window() {
    let mut app = TestApp::new();
    let mut window = app.open_window(|_, cx| InputProbe {
        focus: cx.focus_handle(),
        text: String::new(),
        pressed: vec![],
        released: vec![],
    });
    window.draw();
    window.simulate_input("x");
    assert!(window.read(|s, _| s.text.is_empty()));
    window.update(|s, w, cx| s.focus.focus(w, cx));
    window.draw();
    window.simulate_input("ab");
    assert_eq!(window.read(|s, _| s.text.clone()), "ab");
    let stroke = Keystroke {
        modifiers: Modifiers {
            shift: true,
            ..Default::default()
        },
        key: "f1".into(),
        key_char: None,
    };
    window.simulate_event(KeyDownEvent {
        keystroke: stroke.clone(),
        is_held: true,
        prefer_character_input: false,
    });
    window.simulate_event(KeyUpEvent { keystroke: stroke });
    window.read(|s, _| {
        let k = s.pressed.last().unwrap();
        assert_eq!(
            (k.key, k.keycode, k.modifiers, k.repeat),
            (keys::F1, 0, SHIFT_MODIFIER, true)
        );
        assert!(!s.released.last().unwrap().repeat);
    });
    window.update(|_, w, cx| {
        let _: &lawn_toolkit::wayland::wayland_window::WaylandWindow = w;
        assert_eq!(WindowStates::read(w).activated, w.is_window_active());
        // Active window is a GPUI application scope, not a global seat identifier.
        if let Some(active) = Keyboard::focus(cx) {
            assert_eq!(active, w.window_handle());
        }
        w.blur(cx);
    });
    window.draw();
    window.simulate_input("y");
    assert_eq!(window.read(|s, _| s.text.clone()), "ab");
}
