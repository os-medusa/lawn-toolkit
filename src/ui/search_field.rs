// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::{color_mixer::ColorRecipe, text_field::TextField};
#[derive(Clone)]
pub struct SearchFieldStyle {
    pub inset: f32,
    pub gap: f32,
    pub hit_margin: f32,
    pub fill: Option<ColorRecipe>,
    pub glyph_color: Option<ColorRecipe>,
}
impl Default for SearchFieldStyle {
    fn default() -> Self {
        Self {
            inset: 12.,
            gap: 8.,
            hit_margin: 7.,
            fill: None,
            glyph_color: None,
        }
    }
}
impl SearchFieldStyle {
    pub const GLYPH_SIZE: f32 = 14.;
    pub fn text_margins(&self, empty: bool) -> (f32, f32) {
        let end = self.inset + Self::GLYPH_SIZE + self.gap;
        (end, if empty { self.inset } else { end })
    }
}
pub struct SearchField {
    pub field: TextField,
    pub style: SearchFieldStyle,
}
impl SearchField {
    pub fn new(placeholder: impl Into<String>) -> Self {
        let mut field = TextField::default();
        field.placeholder = placeholder.into();
        field.frame_visible = false;
        Self {
            field,
            style: SearchFieldStyle::default(),
        }
    }
    #[cfg(feature = "gpui-fast")]
    pub fn into_view(
        self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<super::text_field_view::TextFieldView>,
    ) -> super::text_field_view::TextFieldView {
        super::text_field_view::TextFieldView::search(self, window, cx)
    }
}
