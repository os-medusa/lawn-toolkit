// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Multiline editor, sharing the same EditableText undo, selection and IME
//! state as TextField. Native keyboard movement uses actual shaped lines.
use super::{geometry::Margins, label::TextAlignment, text_field::TextField};
use std::ops::Range;
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WrapMode {
    NoWrap,
    #[default]
    WordWrap,
    WrapAnywhere,
    Wrap,
}
#[derive(Clone)]
pub struct TextAreaStyle {
    pub wrap: WrapMode,
    pub padding: Margins,
    pub alignment: TextAlignment,
    pub vertically_centered: bool,
    pub persistent_selection: bool,
    /// An explicitly constrained viewport. Without a height the area grows
    /// naturally with the wrapped text, as in a Cutefish Column.
    pub viewport_height: Option<f32>,
}
impl Default for TextAreaStyle {
    fn default() -> Self {
        Self {
            wrap: WrapMode::WordWrap,
            padding: Margins::all(6.),
            alignment: TextAlignment::Left,
            vertically_centered: false,
            persistent_selection: false,
            viewport_height: None,
        }
    }
}
pub struct TextArea {
    pub field: TextField,
    pub style: TextAreaStyle,
}
impl Default for TextArea {
    fn default() -> Self {
        Self::new("")
    }
}
impl TextArea {
    pub fn new(text: impl Into<String>) -> Self {
        let mut field = TextField::new(text);
        field.multiline = true;
        Self {
            field,
            style: Default::default(),
        }
    }
    #[cfg(feature = "gpui-fast")]
    pub fn into_view(
        self,
        w: &mut gpui::Window,
        cx: &mut gpui::Context<super::text_field_view::TextFieldView>,
    ) -> super::text_field_view::TextFieldView {
        super::text_field_view::TextFieldView::area(self, w, cx)
    }
}
/// Triple-click granularity is a paragraph (not the entire document).
pub fn paragraph_at(text: &str, at: usize) -> Range<usize> {
    let mut p = at.min(text.len());
    while !text.is_char_boundary(p) {
        p -= 1
    }
    let lo = text[..p].rfind('\n').map_or(0, |i| i + 1);
    let hi = text[p..].find('\n').map_or(text.len(), |i| i + p);
    lo..hi
}
