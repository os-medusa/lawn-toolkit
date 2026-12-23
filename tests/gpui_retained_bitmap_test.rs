// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, Context, DevicePixels as D, DynamicTextureId, DynamicTexturePlatform, Size, TestApp,
    Window, canvas, point, prelude::*, set_dynamic_texture_platform, size,
};
use lawn_toolkit::{
    base::geometry::Rect,
    ui::{
        bitmap::{Bitmap, Format},
        canvas_2d::RetainedBitmap,
    },
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
#[derive(Default)]
struct Calls {
    creates: Vec<(Size<D>, Vec<u8>)>,
    updates: Vec<(Bounds<D>, Vec<u8>)>,
    removed: usize,
}
#[derive(Default)]
struct Recording {
    calls: Mutex<Calls>,
    refuse: AtomicBool,
}
impl DynamicTexturePlatform for Recording {
    fn create_texture(&self, _: DynamicTextureId, s: Size<D>, bytes: &[u8]) -> gpui::Result<()> {
        self.calls.lock().unwrap().creates.push((s, bytes.to_vec()));
        Ok(())
    }
    fn update_texture(&self, _: DynamicTextureId, b: Bounds<D>, bytes: &[u8]) -> gpui::Result<()> {
        if self.refuse.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("pending upload").into());
        }
        self.calls.lock().unwrap().updates.push((b, bytes.to_vec()));
        Ok(())
    }
    fn remove_texture(&self, _: DynamicTextureId) {
        self.calls.lock().unwrap().removed += 1;
    }
}
struct Host(RetainedBitmap);
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let b = self.0.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                b.paint(bounds, window).unwrap();
            },
        )
        .size_full()
    }
}
#[test]
fn native_texture_created_only_after_change_and_updated_only_in_dirty_area() {
    let backend = Arc::new(Recording::default());
    set_dynamic_texture_platform(backend.clone());
    let mut pxs = Bitmap::new(4, 4, Format::Argb32Premultiplied);
    pxs.fill(0xff0000ff);
    let retained = RetainedBitmap::new(&pxs);
    assert_eq!(retained.byte_count(), 64);
    assert!(RetainedBitmap::default().is_null());
    let mut app = TestApp::new();
    let mut w = app.open_window(|_, _| Host(retained.clone()));
    w.draw();
    assert!(backend.calls.lock().unwrap().creates.is_empty());
    pxs.set_pixel(2, 2, 0x80800000);
    retained.update(&pxs, Rect::new(2, 2, 1, 1));
    w.update(|_, win, cx| {
        win.refresh();
        cx.notify()
    });
    w.draw();
    {
        let calls = backend.calls.lock().unwrap();
        assert_eq!(calls.creates.len(), 1);
        assert_eq!(calls.creates[0].0, size(D(4), D(4)));
        assert_eq!(&calls.creates[0].1[40..44], &[0, 0, 255, 128]);
    }
    pxs.set_pixel(1, 1, 0xff00ff00);
    pxs.set_pixel(2, 2, 0xffffffff);
    retained.clone().update(&pxs, Rect::new(1, 1, 1, 1));
    retained.update(&pxs, Rect::new(2, 2, 1, 1));
    retained.update(&Bitmap::new(1, 1, Format::Alpha8), Rect::new(0, 0, 1, 1));
    retained.update(&pxs, Rect::new(i32::MAX, i32::MAX, 2, 4));
    backend.refuse.store(true, Ordering::Relaxed);
    w.update(|_, win, cx| {
        win.refresh();
        cx.notify()
    });
    w.draw();
    // A refused region is drawn via a snapshot, not lost. The next paint retries it.
    backend.refuse.store(false, Ordering::Relaxed);
    w.update(|_, win, cx| {
        win.refresh();
        cx.notify()
    });
    w.draw();
    {
        let calls = backend.calls.lock().unwrap();
        assert_eq!(calls.creates.len(), 1);
        assert_eq!(calls.updates.len(), 1);
        assert_eq!(
            calls.updates[0].0,
            Bounds::new(point(D(1), D(1)), size(D(2), D(2)))
        );
        assert_eq!(
            calls.updates[0].1,
            &[
                0, 255, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 255, 255, 255
            ]
        );
    }
    drop(w);
    drop(app);
    drop(retained);
    assert_eq!(backend.calls.lock().unwrap().removed, 1);
}
