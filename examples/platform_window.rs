// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Run under a graphical Wayland session: cargo run --features gallery --example platform_window
use gpui::{AppContext, AsyncApp};
use lawn_toolkit::ui::{
    application::Application,
    file_drop_area::{FileDropArea, FileDropEventKind},
    label::Label,
    window::WindowSpec,
};
fn main() {
    Application::default().with_id("lawn-platform-example").run(
        gpui_platform::application(),
        |cx| {
            let mut spec = WindowSpec {
                title: "Lawn".into(),
                ..Default::default()
            };
            spec.restore_size("lawn-platform-example", "main");
            let window = spec.show(cx, |_, cx| {
                let text = cx.new(|_| Label::new("Drop a file here"));
                let drop_area = cx.new(|_| {
                    let mut area = FileDropArea::new();
                    area.add_child(text.clone());
                    area
                });
                cx.subscribe(&drop_area, move |_, event: &FileDropEventKind, cx| {
                    if let FileDropEventKind::Dropped(urls) = event {
                        text.update(cx, |label, cx| {
                            label.set_text(urls.join("\n"));
                            cx.notify()
                        });
                    }
                })
                .detach();
                drop_area.into()
            });
            cx.spawn(async move |cx: &mut AsyncApp| {
                if let Err(e) = window.await {
                    eprintln!("Could not open the native window: {e}");
                    let _ = cx.update(|cx| cx.quit());
                }
            })
            .detach();
        },
    );
}
