// SPDX-License-Identifier: BSD-3-Clause
//! Passive tooltip contents in the Lawn Dock style. The owning GPUI tooltip
//! or native popup host retains all show/hide timing, focus and placement.
use super::{label::Label, theme::Theme};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, Rgba,
    StatefulInteractiveElement, Styled, Window, div, px,
};

/// A reusable text tooltip view. Pass the entity to GPUI's native
/// `tooltip` callback, or render it within the application's existing
/// tooltip host. This is deliberately not a popup/overlay controller.
pub struct TooltipContent(String);
impl TooltipContent {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }
    pub fn text(&self) -> &str {
        &self.0
    }
}
impl Render for TooltipContent {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Match the existing Dock's tooltip content presentation exactly.
        // Base Tooltip 1.1.0 creates an unnamed role and exposes no public
        // accessible-label setter. Use GPUI's own named semantic content
        // rather than ship an unnamed nested Tooltip role.
        let theme = Theme::current(cx);
        div()
            .id(("lawn-tooltip-content", cx.entity_id()))
            .role(gpui::Role::Tooltip)
            .aria_label(self.0.clone())
            .px(px((theme.large_spacing * 0.75) as f32))
            .py(px((theme.large_spacing * 0.5) as f32))
            .rounded(px(theme.medium_radius as f32))
            .bg(Rgba::from(theme.second_background))
            .child(Label::new(&self.0).element(w, cx))
    }
}
