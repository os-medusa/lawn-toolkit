// SPDX-License-Identifier: BSD-3-Clause
//! Native Wayland layer-shell + compositor blur. No additional renderer.
//! Run: cargo run --features gallery --example native_blur_panel
//! Exit with Ctrl+C in the launching terminal.
use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowKind, WindowOptions, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    point, px, rgb, rgba, size,
};

struct Panel;
impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            // Alpha tint: the compositor provides the blurred background, not this color.
            .bg(rgba(0x242830bd))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(0xffffff))
            .child("Lawn · native Wayland panel")
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let height = px(44.);
        let task = cx.open_window(
            WindowOptions {
                // The zero width asks the compositor for the anchored output width.
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(0.), height),
                ))),
                kind: WindowKind::LayerShell(LayerShellOptions {
                    namespace: "lawn-native-blur-panel".into(),
                    layer: Layer::Top,
                    anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
                    exclusive_zone: Some(height),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    ..Default::default()
                }),
                window_background: WindowBackgroundAppearance::Blurred,
                window_decorations: Some(WindowDecorations::Client),
                titlebar: None,
                focus: false,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            |window, cx| {
                window.set_client_inset(px(0.));
                cx.new(|_| Panel)
            },
        );
        cx.spawn(async move |cx: &mut AsyncApp| {
            if let Err(error) = task.await {
                eprintln!("Cannot open a native layer-shell panel: {error}");
                let _ = cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
