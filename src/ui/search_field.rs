// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::{color_mixer::ColorRecipe, geometry::RectF, text_field::TextField};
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
    pub const FOCUS_RING: f32 = 2.;
    pub fn set_fill(&mut self, fill: Option<ColorRecipe>) {
        self.fill = fill;
    }
    pub fn set_icon_metrics(&mut self, inset: f32, gap: f32, hit_margin: f32) {
        self.inset = inset;
        self.gap = gap;
        self.hit_margin = hit_margin;
    }
    pub fn set_glyph_color(&mut self, color: Option<ColorRecipe>) {
        self.glyph_color = color;
    }
    /// ClearButton's original hit area, in the field's local coordinates.
    pub fn clear_button_rect(&self, width: f64, height: f64) -> RectF {
        let side = f64::from(Self::GLYPH_SIZE + 2. * self.hit_margin);
        RectF {
            x: width - f64::from(self.inset + Self::GLYPH_SIZE + self.hit_margin),
            y: (height - side) / 2.,
            width: side,
            height: side,
        }
    }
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
    pub fn set_fill(&mut self, fill: Option<ColorRecipe>) {
        self.style.set_fill(fill);
    }
    pub fn set_icon_metrics(&mut self, inset: f32, gap: f32, hit_margin: f32) {
        self.style.set_icon_metrics(inset, gap, hit_margin);
    }
    pub fn set_glyph_color(&mut self, color: Option<ColorRecipe>) {
        self.style.set_glyph_color(color);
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
