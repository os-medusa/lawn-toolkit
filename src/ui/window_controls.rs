// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native GPUI controls, and an offscreen bitmap export for external frames.
//! The CPU exporter preserves the original plate/rim math without replacing
//! the live GPUI window renderer or sampling its backdrop.
use super::{
    color_id::ColorId,
    color_provider::ColorProvider,
    geometry::{Color, RectF},
};
pub const BUTTON: f64 = 22.;
pub const SPACING: f64 = 6.;
pub const COLORED_SPACING: f64 = 1.;
pub const SHADOW_MARGIN: f64 = 5.;
pub const DIALOG_CLOSE_INSET: f64 = 10.;
pub const DIALOG_HEADER_HEIGHT: f64 = 2. * DIALOG_CLOSE_INSET + BUTTON;
#[derive(Clone, Debug)]
pub struct State<'a> {
    pub artwork: &'a str,
    pub colored: bool,
    pub dark: bool,
    pub active: bool,
    pub enabled: bool,
    pub hovered: bool,
    pub pressed: bool,
}
impl Default for State<'_> {
    fn default() -> Self {
        Self {
            artwork: "",
            colored: false,
            dark: false,
            active: false,
            enabled: true,
            hovered: false,
            pressed: false,
        }
    }
}
pub fn ink_color(dark: bool, strong: bool) -> Color {
    Color::rgb(if dark { 0xffffff } else { 0x0c0c0c }).with_alpha(if strong { 1. } else { 0.5 })
}
pub fn visual_rect(bounds: RectF, state: &State) -> RectF {
    if state.is_colored() {
        return bounds;
    }
    let side = bounds.width.min(bounds.height);
    let reach = 1.5 * 0.1 * side;
    let offset = side * 0.06;
    bounds.adjusted(
        -reach.ceil(),
        -(reach - offset).ceil(),
        reach.ceil(),
        (reach + offset).ceil(),
    )
}
impl State<'_> {
    pub fn is_colored(&self) -> bool {
        self.colored && self.artwork != "dialog-close"
    }
    pub fn shows_glyph(&self) -> bool {
        !self.artwork.is_empty()
            && (!self.is_colored() || self.enabled && (self.hovered || self.pressed))
    }
    pub fn colored_palette(&self, provider: &ColorProvider) -> (Color, Color) {
        let tint = provider.get(ColorId::HeaderButtonTint);
        if !(self.enabled && (self.active || self.hovered || self.pressed)) {
            return (
                tint.with_alpha(
                    (if self.dark { 0.30 } else { 0.20 }) + if self.pressed { 0.12 } else { 0. },
                ),
                tint,
            );
        }
        let base = Color::rgb(match self.artwork {
            "close" => 0xee5a6a,
            "minimize" => 0xf4b63f,
            _ => 0x3cc68a,
        });
        let dim = |c: u8| (f64::from(c) * 0.8) as u8;
        (
            if self.pressed {
                Color {
                    r: dim(base.r),
                    g: dim(base.g),
                    b: dim(base.b),
                    ..base
                }
            } else {
                base
            },
            Color::rgb(0).with_alpha(0.6),
        )
    }
}
#[cfg(feature = "gpui-fast")]
pub(crate) mod native {
    use super::*;
    use crate::ui::icon::with_glyph_data;
    use gpui::{
        BoxShadow, Div, Rgba, div, linear_color_stop, linear_gradient, prelude::*, px, svg,
    };
    pub(crate) fn glyph(
        name: &str,
        logical: f64,
        draw_size: f64,
        ink: Color,
        opacity: f32,
    ) -> Option<gpui::Svg> {
        with_glyph_data(name, logical, |data| {
            svg()
                .data(data)
                .size(px(draw_size as f32))
                .text_color(Rgba::from(ink))
                .opacity(opacity)
        })
    }
    /// The native two-stop sheen, border and shadow replace the Skia-specific
    /// plate body. Keep the original endpoints, tint, shadow and geometry.
    pub(crate) fn plate(dark: bool, side: f64) -> Div {
        let white = Color::rgb(0xffffff);
        let black = Color::rgb(0);
        let strength = if dark { 0.25 } else { 1. };
        let mut el = div()
            .absolute()
            .inset_0()
            .rounded_full()
            .bg(linear_gradient(
                180.,
                linear_color_stop(Rgba::from(white.with_alpha(0.04 * strength)), 0.3),
                linear_color_stop(Rgba::from(white.with_alpha(0.32 * strength)), 0.75),
            ))
            .border(px(0.5))
            .border_color(Rgba::from(if dark {
                white.with_alpha(0.14)
            } else {
                black.with_alpha(0.2)
            }));
        if !dark {
            let mut shadow = BoxShadow::new(
                px(0.),
                px((side * 0.06) as f32),
                Rgba::from(black.with_alpha(0.04)).into(),
            );
            shadow.blur_radius = px((side * 0.2) as f32);
            el = el.shadow(vec![shadow]);
        }
        el
    }
    pub fn control(state: &State, side: f64, provider: &ColorProvider) -> Div {
        let artwork = (14. * side / BUTTON).round();
        let mut el = div()
            .relative()
            .size(px(side as f32))
            .flex()
            .items_center()
            .justify_center()
            .opacity(if state.enabled { 1. } else { 0.35 });
        let ink = if state.is_colored() {
            let (fill, ink) = state.colored_palette(provider);
            el = el.child(
                div()
                    .absolute()
                    .size(px(artwork as f32))
                    .rounded_full()
                    .bg(Rgba::from(fill))
                    .border(px(0.5))
                    .border_color(Rgba::from(Color::rgb(0).with_alpha(0.12))),
            );
            ink
        } else {
            el = el.child(plate(state.dark, side));
            if state.enabled && (state.pressed || state.hovered) {
                el = el.child(
                    div().absolute().inset_0().rounded_full().bg(Rgba::from(
                        Color::rgb(if state.dark { 0xffffff } else { 0 })
                            .with_alpha(if state.pressed { 0.08 } else { 0.04 }),
                    )),
                );
            }
            ink_color(state.dark, state.active || state.hovered)
        };
        if state.shows_glyph() {
            let name = if state.artwork == "dialog-close" {
                "close"
            } else {
                state.artwork
            };
            el = el.children(glyph(
                &format!("window-control-{name}"),
                artwork,
                artwork,
                ink,
                1.,
            ));
        }
        el
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::control;

#[path = "window_controls_bitmap.rs"]
mod bitmap_render;
pub use bitmap_render::render;
