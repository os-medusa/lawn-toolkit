// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Context, ImageSource, TestApp, Window, canvas, prelude::*};
use lawn_toolkit::ui::dated_icon::{CalendarLabel, image_source};
use std::{cell::Cell, rc::Rc};
struct Host {
    s: ImageSource,
    ready: Rc<Cell<bool>>,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let s = self.s.clone();
        let ready = self.ready.clone();
        canvas(
            move |_, w, cx| {
                if let ImageSource::Custom(ref make) = s
                    && let Some(Ok(im)) = make(w, cx)
                {
                    ready.set(
                        im.size(0).width.0 == 64
                            && im.as_bytes(0).is_some_and(|b| {
                                b.chunks_exact(4).any(|p| p[3] > 0 && p[2] > p[0])
                            }),
                    );
                }
            },
            |_, _, _, _| {},
        )
        .size_full()
    }
}
#[test]
fn native_asset_decodes_localized_day_to_visible_pixels() {
    let root = std::env::temp_dir().join(format!("lawn-dated-asset-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let template = root.join("dated.svg");
    let art = root.join("fallback.svg");
    std::fs::write(&template,r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64"><rect id="weekday" x="0" y="2" width="64" height="14" fill="red"/><rect id="day" x="0" y="22" width="64" height="32" fill="red"/></svg>"##).unwrap();
    let ready = Rc::new(Cell::new(false));
    let mut app = TestApp::new();
    let mut w = app.open_window(|_, _| Host {
        s: image_source(
            &art,
            template.clone(),
            64,
            64,
            CalendarLabel {
                day: 26,
                weekday: "sat.",
                territory: "GB",
            },
        ),
        ready: ready.clone(),
    });
    w.draw();
    app.run_until_parked();
    w.draw();
    assert!(ready.get());
    let _ = std::fs::remove_dir_all(root);
}
