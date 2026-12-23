// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! FishUI's icon on a round plate. File sources use GPUI's untinted image
//! loader, glyphs its SVG mask. Named sources use the toolkit icon-theme lookup.
use super::{
    color_id::ColorId,
    color_provider::ColorProvider,
    geometry::{Color, PointF, RectF, SizeF},
    header_button::PointerButton,
};
pub struct RoundImageButton {
    icon_name: String,
    source: String,
    size: f64,
    icon_margins: f64,
    icon_size: f64,
    icon_offset: PointF,
    icon_color: Option<Color>,
    background_color: Option<Color>,
    hovered_color: Option<Color>,
    pressed_color: Option<Color>,
    icon_opacity: Option<f64>,
    highlighted: bool,
    checked: bool,
    pointer: PointerButton,
}
impl Default for RoundImageButton {
    fn default() -> Self {
        Self::new("", 32.)
    }
}
impl RoundImageButton {
    pub fn new(name: impl Into<String>, size: f64) -> Self {
        Self {
            icon_name: name.into(),
            source: String::new(),
            size,
            icon_margins: 0.,
            icon_size: 0.,
            icon_offset: PointF::default(),
            icon_color: None,
            background_color: None,
            hovered_color: None,
            pressed_color: None,
            icon_opacity: None,
            highlighted: false,
            checked: false,
            pointer: PointerButton::default(),
        }
    }
    pub fn set_button_size(&mut self, value: f64) {
        self.size = value
    }
    pub fn button_size(&self) -> f64 {
        self.size
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: self.size,
            height: self.size,
        }
    }
    pub fn set_icon_margins(&mut self, value: f64) {
        self.icon_margins = value;
    }
    pub fn set_icon_size(&mut self, value: f64) {
        self.icon_size = value;
    }
    pub fn icon_size(&self) -> f64 {
        if self.icon_size > 0. {
            self.icon_size
        } else {
            self.size - 2. * self.icon_margins
        }
        .round()
    }
    pub fn set_icon_offset(&mut self, value: PointF) {
        self.icon_offset = value;
    }
    pub fn set_icon_name(&mut self, value: impl Into<String>) {
        self.icon_name = value.into();
    }
    pub fn icon_name(&self) -> &str {
        &self.icon_name
    }
    pub fn set_source(&mut self, value: impl Into<String>) {
        self.source = value.into();
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn set_icon_color(&mut self, value: Option<Color>) {
        self.icon_color = value;
    }
    pub fn set_background_color(&mut self, value: Option<Color>) {
        self.background_color = value;
    }
    pub fn set_hovered_color(&mut self, value: Option<Color>) {
        self.hovered_color = value;
    }
    pub fn set_pressed_color(&mut self, value: Option<Color>) {
        self.pressed_color = value;
    }
    pub fn set_highlighted(&mut self, value: bool) {
        self.highlighted = value;
    }
    pub fn is_highlighted(&self) -> bool {
        self.highlighted
    }
    pub fn set_checked(&mut self, value: bool) {
        self.checked = value;
    }
    pub fn is_checked(&self) -> bool {
        self.checked
    }
    pub fn set_icon_opacity(&mut self, value: Option<f64>) {
        self.icon_opacity = value;
    }
    pub fn set_enabled(&mut self, value: bool) {
        self.pointer.enable(value);
    }
    pub fn is_enabled(&self) -> bool {
        self.pointer.enabled
    }
    pub fn is_pressed(&self) -> bool {
        self.pointer.pressed
    }
    pub fn icon_position(&self) -> PointF {
        let center = (self.size - self.icon_size()) / 2.;
        PointF {
            x: (center + self.icon_offset.x).round(),
            y: (center + self.icon_offset.y).round(),
        }
    }
    pub fn plate(&self, provider: &ColorProvider) -> Color {
        if !self.is_enabled() {
            Color::rgb(0).with_alpha(0.)
        } else if self.pointer.pressed || self.checked {
            self.pressed_color
                .unwrap_or_else(|| provider.get(ColorId::RoundButtonPressed))
        } else if self.pointer.hovered || self.highlighted {
            self.hovered_color
                .unwrap_or_else(|| provider.get(ColorId::RoundButtonHovered))
        } else {
            self.background_color
                .unwrap_or(Color::rgb(0).with_alpha(0.))
        }
    }
    pub fn plate_geometry(&self, ratio: f64) -> RectF {
        let icon = self.icon_size();
        let p = self.icon_position();
        let mut pixels = ((self.size - 2. * (self.size * 0.1).round()) * ratio).round() as i64;
        if (pixels - (icon * ratio).round() as i64) % 2 != 0 {
            pixels -= 1;
        }
        let side = pixels as f64 / ratio;
        RectF {
            x: p.x + (icon - side) / 2.,
            y: p.y + (icon - side) / 2.,
            width: side,
            height: side,
        }
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        button::ButtonClicked,
        header_button::native::{PointerView, interactive},
        window_controls::native::glyph,
    };
    use gpui::{Context, EventEmitter, Render, Rgba, Window, div, prelude::*, px};
    impl EventEmitter<ButtonClicked> for RoundImageButton {}
    impl PointerView for RoundImageButton {
        fn pointer(&mut self) -> &mut PointerButton {
            &mut self.pointer
        }
    }
    impl Render for RoundImageButton {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let provider = ColorProvider::current(cx);
            let icon = self.icon_size();
            let pos = self.icon_position();
            let ratio = f64::from(window.scale_factor());
            let mut el = div().relative().flex_shrink_0().size(px(self.size as f32));
            let plate = self.plate(provider);
            if plate.a > 0 {
                let r = self.plate_geometry(ratio);
                el = el.child(
                    div()
                        .absolute()
                        .left(px(r.x as f32))
                        .top(px(r.y as f32))
                        .size(px(r.width as f32))
                        .rounded_full()
                        .bg(Rgba::from(plate)),
                );
            }
            let opacity =
                self.icon_opacity
                    .unwrap_or(if self.is_enabled() { 1. } else { 0.35 }) as f32;
            if !self.icon_name.is_empty() {
                let extent = (icon * ratio).round().max(1.) / ratio;
                if let Some(g) = glyph(
                    &self.icon_name,
                    extent,
                    extent,
                    self.icon_color.unwrap_or(provider.theme().text),
                    opacity,
                ) {
                    el = el.child(
                        g.absolute()
                            .left(px((pos.x + (icon - extent) / 2.) as f32))
                            .top(px((pos.y + (icon - extent) / 2.) as f32)),
                    );
                }
            } else if !self.source.is_empty() {
                el = el.child(
                    div()
                        .absolute()
                        .left(px(pos.x as f32))
                        .top(px(pos.y as f32))
                        .size(px(icon as f32))
                        .opacity(opacity)
                        .child(crate::ui::icon::theme_icon(&self.source, icon, window, cx)),
                );
            }
            let label = if self.icon_name.is_empty() {
                &self.source
            } else {
                &self.icon_name
            };
            interactive(el, label.clone(), self.is_enabled(), cx)
        }
    }
}
