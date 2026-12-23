// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Same layout as Label, with an optional single-pixel second paint.
use super::{
    geometry::{Color, RectF},
    label::Label,
};
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Style {
    #[default]
    Normal,
    Raised,
    Sunken,
}
#[derive(Clone)]
pub struct StyledLabel {
    pub label: Label,
    style: Style,
    color: Color,
}
impl StyledLabel {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            label: Label::new(text),
            style: Style::Normal,
            color: Color::rgb(0),
        }
    }
    pub fn set_style(&mut self, style: Style, color: Color) {
        self.style = style;
        self.color = color
    }
    pub fn style(&self) -> Style {
        self.style
    }
    pub fn visual_rect(&self, r: RectF) -> RectF {
        match self.style {
            Style::Normal => r,
            Style::Raised => r.adjusted(0., 0., 0., 1.),
            Style::Sunken => r.adjusted(0., -1., 0., 0.),
        }
    }
}
#[cfg(feature = "gpui-fast")]
mod native {
    use super::{Style, StyledLabel};
    use gpui::{prelude::*, *};
    impl StyledLabel {
        pub fn element(&self, w: &Window, cx: &App) -> Div {
            let foreground = self.label.element(w, cx);
            if self.style == Style::Normal {
                return foreground;
            }
            let dy = if self.style == Style::Raised { 1. } else { -1. };
            div()
                .relative()
                .child(
                    self.label
                        .element_with_color(Some(self.color), w, cx)
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(dy))
                        .bottom(px(-dy)),
                )
                .child(foreground)
        }
    }
    impl Render for StyledLabel {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.element(w, cx)
        }
    }
}
