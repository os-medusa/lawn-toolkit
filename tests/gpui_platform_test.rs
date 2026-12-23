// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Bounds, ExternalPaths, FileDropEvent, TestApp, WindowBounds, WindowKind,
    WindowOptions, point, px, size,
};
use lawn_toolkit::{
    base::{file::TemporaryDirectory, settings::Settings},
    ui::{
        self,
        application::Application,
        clipboard::{Clipboard, ClipboardError, ClipboardMode, MimeData},
        file_drop_area::{FileDropArea, FileDropEventKind},
        label::Label,
        platform_window::PopupPlacement,
        window::{Window, WindowSpec},
        window_restore::WindowRestore,
    },
};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};
fn options(w: f32, h: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(w), px(h)),
        ))),
        ..Default::default()
    }
}
#[test]
fn clipboard_preserves_plain_text_and_blocks_fake_file_exports() {
    let mut a = TestApp::new();
    a.update(|cx| Clipboard::set_text(cx, ClipboardMode::Clipboard, "Копия").unwrap());
    assert_eq!(
        a.read_from_clipboard().unwrap().text().as_deref(),
        Some("Копия")
    );
    let t = a.update(|cx| Clipboard::request(cx, ClipboardMode::Clipboard));
    let seen = Rc::new(RefCell::new(None));
    let m = seen.clone();
    a.spawn(move |_| async move { *m.borrow_mut() = Some(t.await.unwrap()) })
        .detach();
    a.run_until_parked();
    assert_eq!(
        seen.borrow().as_ref().unwrap().text(),
        Some("Копия".as_bytes())
    );
    let mut d = MimeData::default();
    d.set_urls(&["file:///tmp/a"]);
    assert!(matches!(
        a.update(|cx| Clipboard::set_mime_data(cx, ClipboardMode::Clipboard, &d)),
        Err(ClipboardError::UnsupportedMime(_))
    ));
    assert_eq!(
        a.read_from_clipboard().unwrap().text().as_deref(),
        Some("Копия")
    );
    a.update(|cx| Clipboard::clear(cx, ClipboardMode::Clipboard).unwrap());
    assert!(a.read_from_clipboard().unwrap().entries.is_empty());
}
#[test]
fn file_drop_filters_external_paths_and_leaves_after_cancel() {
    let mut a = TestApp::new();
    let mut w = a.open_window_with_options(options(200., 80.), |_, _| {
        let mut s = FileDropArea::new();
        s.set_filter(|u| u.ends_with(".txt"));
        s
    });
    let view = w.update(|_, _, cx| cx.entity());
    let events = Rc::new(RefCell::new(vec![]));
    let e = events.clone();
    let _sub = a.update(|cx| {
        cx.subscribe(&view, move |_, v: &FileDropEventKind, _| {
            e.borrow_mut().push(v.clone())
        })
    });
    w.draw();
    let pos = point(px(30.), px(20.));
    let paths = ExternalPaths(
        [PathBuf::from("/skip"), PathBuf::from("/two words.txt")]
            .into_iter()
            .collect(),
    );
    w.simulate_event(FileDropEvent::Entered {
        position: pos,
        paths: paths.clone(),
    });
    assert!(w.read(|s, _| s.contains_drag()));
    w.draw();
    w.simulate_event(FileDropEvent::Exited);
    assert!(!w.read(|s, _| s.contains_drag()));
    w.draw();
    w.simulate_event(FileDropEvent::Entered {
        position: pos,
        paths,
    });
    w.draw();
    w.simulate_event(FileDropEvent::Submit { position: pos });
    w.draw();
    assert_eq!(
        *events.borrow(),
        [
            FileDropEventKind::ContainsDragChanged(true),
            FileDropEventKind::ContainsDragChanged(false),
            FileDropEventKind::ContainsDragChanged(true),
            FileDropEventKind::ContainsDragChanged(false),
            FileDropEventKind::Dropped(vec!["file:///two%20words.txt".into()])
        ]
    );
}
#[test]
fn window_uses_native_parent_anchor_screen_and_public_show() {
    let mut a = TestApp::new();
    a.update(|cx| Application::default().with_id("lawn-files").install(cx));
    let task = a.update(|cx| {
        let opts = WindowSpec::default().options(WindowKind::Normal, cx);
        assert_eq!(opts.app_id.as_deref(), Some("lawn-files"));
        assert_eq!(
            opts.window_bounds.unwrap().get_bounds().size,
            size(px(640.), px(480.))
        );
        WindowSpec {
            title: "Files".into(),
            ..Default::default()
        }
        .show(cx, |_, cx| cx.new(|_| Label::new("Files")).into())
    });
    let result = Rc::new(RefCell::new(None));
    let x = result.clone();
    a.spawn(move |_| async move { *x.borrow_mut() = Some(task.await.unwrap()) })
        .detach();
    a.run_until_parked();
    let h = result.borrow().unwrap();
    a.update(|cx| {
        h.update(cx, |s, w, cx| {
            assert!(!s.is_popup());
            assert_eq!(Application::windows(cx).len(), 1);
            let screens = Application::screens(cx);
            assert!(screens.iter().any(|s| s.primary));
            let WindowKind::AnchoredPopup(p) =
                PopupPlacement::default().native(w.window_handle(), true)
            else {
                panic!()
            };
            assert!(p.grab);
            assert_eq!(p.parent, w.window_handle());
            assert_eq!(p.anchor, gpui::popup::PopupAnchor::BottomLeft);
            assert_eq!(p.gravity, gpui::popup::PopupGravity::BottomRight);
            w.remove_window();
        })
        .unwrap()
    });
}
#[test]
fn native_resize_debounces_then_persists_size() {
    let mut a = TestApp::new();
    a.update(ui::init);
    let d = TemporaryDirectory::new().unwrap();
    let p = d.path().join("restore.conf");
    let r = WindowRestore::new(&p, "main");
    let mut w = a.open_window_with_options(options(200., 100.), move |w, cx| {
        let c = cx.new(|_| Label::new("Body")).into();
        Window::new(
            WindowSpec {
                restore: Some(r),
                ..Default::default()
            },
            false,
            c,
            w,
            cx,
        )
    });
    w.draw();
    w.simulate_resize(size(px(331.), px(186.)));
    a.advance_clock(Duration::from_millis(200));
    w.simulate_resize(size(px(385.), px(200.)));
    a.advance_clock(Duration::from_millis(299));
    assert!(!p.exists());
    a.advance_clock(Duration::from_millis(1));
    a.run_until_parked();
    let s = Settings::new(&p).size_value("WindowSize/main").unwrap();
    assert_eq!((s.width, s.height), (385, 200));
}
