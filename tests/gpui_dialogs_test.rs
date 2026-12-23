// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Bounds, MouseButton, TestApp, WindowBounds, WindowOptions, point, px, size};
use lawn_toolkit::ui::{
    self,
    about_dialog::AboutDialog,
    dialog_window::{ConfirmDialog, Decision},
    file_chooser::{FileChooser, Mode},
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};
fn window_options(width: f32, height: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(width), px(height)),
        })),
        ..Default::default()
    }
}
#[test]
fn about_link_hitbox_and_escape_close_use_real_window() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let closed = Rc::new(Cell::new(0));
    let close = closed.clone();
    let mut w=app.open_window_with_options(window_options(280.,430.),|_,cx|{let mut d=AboutDialog::new(cx);d.set_name("Calendar");d.set_description("A longer description which wraps across lines. Keeps track of your appointments, meetings and events.");d.set_link("https://example.com/lawn");d.on_closed=Some(Rc::new(move|_,_|close.set(close.get()+1)));d});
    w.draw();
    let l = w.update(|s, w, cx| s.layout(280., w, cx));
    assert!(l.description.height > 12.);
    w.simulate_click(point(px(5.), px((l.link.y + 4.) as f32)), MouseButton::Left);
    assert!(app.opened_url().is_none());
    w.simulate_click(
        point(px(140.), px((l.link.y + 4.) as f32)),
        MouseButton::Left,
    );
    assert_eq!(
        app.opened_url().as_deref(),
        Some("https://example.com/lawn")
    );
    w.simulate_keystroke("escape");
    assert_eq!(closed.get(), 1);
}
#[test]
fn confirm_enter_works_even_when_destructive_cancel_has_focus() {
    let mut a = TestApp::new();
    a.update(ui::init);
    let mut w = a.open_window_with_options(window_options(260., 180.), |_, cx| {
        let mut d = ConfirmDialog::new("Delete?", "Cannot undo.", cx);
        d.set_destructive(true, cx);
        d
    });
    w.draw();
    let e = w.update(|_, _, cx| cx.entity());
    let seen = Rc::new(RefCell::new(vec![]));
    let copy = seen.clone();
    let _sub =
        a.update(|cx| cx.subscribe(&e, move |_, v: &Decision, _| copy.borrow_mut().push(*v)));
    w.simulate_keystroke("enter");
    assert_eq!(*seen.borrow(), vec![Decision::Accepted]);
}
#[test]
fn modal_buttons_emit_once_for_pointer_and_cancel_on_escape() {
    let mut a = TestApp::new();
    a.update(ui::init);
    for mouse in [true, false] {
        let mut w = a.open_window_with_options(window_options(260., 180.), |_, cx| {
            ConfirmDialog::new("Save?", "", cx)
        });
        w.draw();
        let e = w.update(|_, _, cx| cx.entity());
        let seen = Rc::new(RefCell::new(vec![]));
        let copy = seen.clone();
        let _sub =
            a.update(|cx| cx.subscribe(&e, move |_, v: &Decision, _| copy.borrow_mut().push(*v)));
        if mouse {
            let r = w.update(|s, w, cx| s.alert.layout(260., w, cx).cancel.unwrap());
            w.simulate_click(
                point(px((r.x + 5.) as f32), px((r.y + 5.) as f32)),
                MouseButton::Left,
            );
        } else {
            w.simulate_keystroke("escape");
        }
        assert_eq!(*seen.borrow(), vec![Decision::Rejected]);
    }
}
#[test]
fn native_save_prompt_returns_selected_path_and_cancel() {
    let mut a = TestApp::new();
    let chooser = FileChooser {
        mode: Mode::SaveFile,
        current_folder: Some(PathBuf::from("/tmp")),
        current_file: Some("draft.txt".into()),
        ..Default::default()
    };
    for accept in [true, false] {
        let task = a.update(|cx| chooser.open(cx).unwrap());
        assert!(a.did_prompt_for_new_path());
        let result = Rc::new(RefCell::new(None));
        let answer = result.clone();
        a.spawn(move |_| async move {
            *answer.borrow_mut() = Some(task.await);
        })
        .detach();
        a.simulate_new_path_selection(move |p| {
            assert_eq!(p, std::path::Path::new("/tmp"));
            accept.then(|| p.join("draft.txt"))
        });
        a.run_until_parked();
        assert_eq!(
            result.borrow_mut().take().unwrap().unwrap(),
            accept.then(|| vec![PathBuf::from("/tmp/draft.txt")])
        );
    }
}
#[test]
fn native_toast_uses_the_window_clock_and_drops_closed_bubbles() {
    use lawn_toolkit::ui::toast::{ANIMATION, Toast};
    use std::time::Duration;
    let mut a = TestApp::new();
    a.update(ui::init);
    let mut w = a.open_window_with_options(window_options(300., 140.), |_, _| Toast::new());
    w.update(|t, w, cx| t.show("Saved", Duration::from_millis(1000), "", None, w, cx));
    w.draw();
    assert_eq!(w.read(|t, _| t.count()), 1);
    a.advance_clock(Duration::from_millis(1001));
    w.update(|_, _, cx| cx.notify());
    w.draw();
    a.advance_clock(ANIMATION);
    w.update(|_, _, cx| cx.notify());
    w.draw();
    assert_eq!(w.read(|t, _| t.count()), 0);
}
#[test]
fn toast_action_click_runs_once_and_dismisses() {
    use lawn_toolkit::ui::toast::{ANIMATION, NORMAL, Toast};
    let mut a = TestApp::new();
    a.update(ui::init);
    let count = Rc::new(Cell::new(0));
    let clicks = count.clone();
    let mut w = a.open_window_with_options(window_options(300., 140.), |_, _| Toast::new());
    w.update(|t, w, cx| {
        t.show(
            "Saved",
            NORMAL,
            "Undo",
            Some(Box::new(move |_, _| clicks.set(clicks.get() + 1))),
            w,
            cx,
        )
    });
    a.advance_clock(ANIMATION);
    w.update(|_, _, cx| cx.notify());
    w.draw();
    w.simulate_mouse_move(point(px(169.), px(84.)));
    w.draw();
    w.simulate_click(point(px(169.), px(84.)), MouseButton::Left);
    assert_eq!(count.get(), 1);
    a.advance_clock(ANIMATION);
    w.update(|_, _, cx| cx.notify());
    w.draw();
    assert_eq!(w.read(|t, _| t.count()), 0);
}

#[test]
fn public_show_opens_one_about_window_and_raises_it_on_repeat() {
    use gpui::AppContext;
    use lawn_toolkit::ui::label::Label;
    let mut a = TestApp::new();
    a.update(ui::init);
    let mut parent =
        a.open_window_with_options(window_options(640., 480.), |_, _| Label::new("parent"));
    let about = a.update(|cx| cx.new(AboutDialog::new));
    let handles = Rc::new(RefCell::new(Vec::new()));
    for _ in 0..2 {
        let task = parent.update(|_, w, cx| AboutDialog::show(about.clone(), w, cx));
        let handles = handles.clone();
        a.spawn(move |_| async move {
            handles.borrow_mut().push(task.await.unwrap());
        })
        .detach();
        a.run_until_parked();
    }
    assert!(a.read_entity(&about, |d, _| d.is_shown()));
    assert_eq!(handles.borrow().len(), 2);
    let first: gpui::AnyWindowHandle = handles.borrow()[0].into();
    let second: gpui::AnyWindowHandle = handles.borrow()[1].into();
    assert_eq!(first, second);
    let h = handles.borrow()[0];
    a.update(|cx| h.update(cx, |d, w, cx| d.close(w, cx)).unwrap());
    assert!(!a.read_entity(&about, |d, _| d.is_shown()));
}
#[test]
fn translated_defaults_refresh_without_replacing_explicit_captions() {
    let mut a = TestApp::new();
    a.update(ui::init);
    let mut w = a.open_window_with_options(window_options(260., 140.), |_, cx| {
        ConfirmDialog::new("Delete?", "", cx)
    });
    w.draw();
    w.read(|s, cx| {
        assert_eq!(
            s.alert.cancel.read(cx).text(),
            ui::translation::tr("Cancel")
        )
    });
    w.update(|s, _, cx| {
        s.set_confirm_text("Remove this item", cx);
        cx.notify();
    });
    w.draw();
    w.read(|s, cx| assert_eq!(s.alert.confirm.read(cx).text(), "Remove this item"));
}
