// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! One plate shared by visible HeaderButtons. Each button emits ButtonClicked.
use super::{
    geometry::{Color, RectF, SizeF},
    header_button::HeaderButton,
    theme::Theme,
    window_controls::native::plate,
};
use gpui::{App, Context, Entity, Render, Rgba, SharedString, Window, div, prelude::*, px};
pub const SEGMENT: f64 = 26.;
const DIVIDER_INSET: f64 = 6.;
#[derive(Default)]
pub struct HeaderButtonGroup {
    buttons: Vec<Entity<HeaderButton>>,
    size: Option<SizeF>,
    header_dark_mode: Option<bool>,
    accessibility_label: Option<SharedString>,
}
impl HeaderButtonGroup {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn visual_rect(&self, bounds: RectF) -> RectF {
        super::window_controls::visual_rect(bounds, &Default::default())
    }
    pub fn buttons(&self) -> &[Entity<HeaderButton>] {
        &self.buttons
    }
    pub fn add_button(
        &mut self,
        glyph: impl Into<String>,
        glyph_size: f64,
        cx: &mut Context<Self>,
    ) -> Entity<HeaderButton> {
        let mut button = HeaderButton::new("", SEGMENT);
        button.set_glyph(glyph, glyph_size);
        button.set_segment(true);
        button.grouped = true;
        button.set_header_dark_mode(self.header_dark_mode);
        let button = cx.new(|_| button);
        cx.observe(&button, |_, _, cx| cx.notify()).detach();
        self.buttons.push(button.clone());
        cx.notify();
        button
    }
    pub fn set_header_dark_mode(&mut self, mode: Option<bool>, cx: &mut Context<Self>) {
        self.header_dark_mode = mode;
        for button in &self.buttons {
            button.update(cx, |b, cx| {
                b.set_header_dark_mode(mode);
                cx.notify();
            });
        }
        cx.notify();
    }
    /// Optional localized label for the passive group. Individual header
    /// buttons keep their existing accessible role and activation contract.
    pub fn set_accessibility_label(&mut self, label: Option<SharedString>, cx: &mut Context<Self>) {
        if self.accessibility_label != label {
            self.accessibility_label = label;
            cx.notify();
        }
    }
    pub fn size_hint(&self, cx: &App) -> SizeF {
        SizeF {
            width: SEGMENT
                * self
                    .buttons
                    .iter()
                    .filter(|b| b.read(cx).is_visible())
                    .count() as f64,
            height: SEGMENT,
        }
    }
    /// Allocation by the parent layout; None returns to the source size hint.
    pub fn set_size(&mut self, size: Option<SizeF>) {
        self.size = size;
    }
}
impl Render for HeaderButtonGroup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self
            .header_dark_mode
            .unwrap_or(Theme::current(cx).dark_mode);
        let size = self.size.unwrap_or_else(|| self.size_hint(cx));
        let buttons: Vec<_> = self
            .buttons
            .iter()
            .filter(|b| b.read(cx).is_visible())
            .collect();
        if buttons.is_empty() {
            return div()
                .relative()
                .flex_shrink_0()
                .flex()
                .w(px(size.width as f32))
                .h(px(size.height as f32))
                .into_any_element();
        }
        // The Base group adds only the accessible Group role. Preserve the
        // original stretch alignment and the existing HeaderButton entities;
        // do not adopt Toolbar's independent keyboard focus traversal.
        let mut el = gpui_base::ToolbarGroup::new(("header-button-group", cx.entity_id()))
            .relative()
            .flex_shrink_0()
            .flex()
            .items_stretch()
            .w(px(size.width as f32))
            .h(px(size.height as f32));
        if let Some(label) = self.accessibility_label.clone() {
            el = el.label(label);
        }
        el = el.child(plate(dark, size.height));
        let width = size.width / buttons.len() as f64;
        let edge = Rgba::from(
            Color::rgb(if dark { 0xffffff } else { 0 }).with_alpha(if dark { 0.14 } else { 0.12 }),
        );
        for (i, &button) in buttons.iter().enumerate() {
            let mut slot = div()
                .relative()
                .flex_shrink_0()
                .w(px(width as f32))
                .h_full();
            let alpha = button.read(cx).segment_alpha();
            if alpha > 0. {
                let radius = px((size.height / 2.) as f32);
                let mut overlay = div().absolute().inset_0().bg(Rgba::from(
                    Color::rgb(if dark { 0xffffff } else { 0 }).with_alpha(alpha),
                ));
                if i == 0 {
                    overlay = overlay.rounded_l(radius);
                }
                if i + 1 == buttons.len() {
                    overlay = overlay.rounded_r(radius);
                }
                slot = slot.child(overlay);
            }
            if i > 0 {
                slot = slot.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(DIVIDER_INSET as f32))
                        .bottom(px(DIVIDER_INSET as f32))
                        .w(px(1. / window.scale_factor()))
                        .bg(edge),
                );
            }
            el = el.child(slot.child(button.clone()));
        }
        el.into_any_element()
    }
}
