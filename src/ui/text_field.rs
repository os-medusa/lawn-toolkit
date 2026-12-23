// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Single-line edit state from ui/text_field.cpp. The GPUI input adapter is TextFieldView.
use super::{color_mixer::ColorRecipe, editable_text::EditableText};
use std::{ops::Range, rc::Rc};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum EchoMode {
    #[default]
    Normal,
    Password,
}
#[derive(Clone, Copy)]
pub enum Movement {
    Left,
    Right,
    Home,
    End,
}
#[derive(Clone)]
struct Marked {
    replaced: Range<usize>,
    text: String,
    selected: Range<usize>,
}
pub type Validator = Rc<dyn Fn(&str) -> bool>;

pub struct TextField {
    edit: EditableText,
    pub(crate) multiline: bool,
    echo: EchoMode,
    password_character: String,
    marked: Option<Marked>,
    validator: Option<Validator>,
    pub input_purpose: super::event::TextPurpose,
    pub input_hints: u32,
    pub maximum_length: usize,
    pub placeholder: String,
    pub read_only: bool,
    pub enabled: bool,
    pub clipboard_enabled: bool,
    pub context_menu_enabled: bool,
    pub font_size: f32,
    pub font_weight: f32,
    pub font_family: String,
    pub centred: bool,
    pub right_aligned: bool,
    pub text_margins: Option<(f32, f32)>,
    pub frame_visible: bool,
    pub fades_when_disabled: bool,
    pub caret_width: f32,
    pub cursor_flash_time: u32,
    pub select_by_mouse: bool,
    pub text_color: Option<ColorRecipe>,
    pub placeholder_color: Option<ColorRecipe>,
    pub selection_color: Option<ColorRecipe>,
    pub selected_text_color: Option<ColorRecipe>,
}
impl Default for TextField {
    fn default() -> Self {
        Self::new("")
    }
}
impl TextField {
    pub fn new(text: impl Into<String>) -> Self {
        let mut edit = EditableText::default();
        edit.set_text(text.into());
        Self {
            edit,
            multiline: false,
            echo: EchoMode::Normal,
            password_character: "•".into(),
            marked: None,
            validator: None,
            input_purpose: Default::default(),
            input_hints: super::event::NO_TEXT_HINT,
            maximum_length: 0,
            placeholder: String::new(),
            read_only: false,
            enabled: true,
            clipboard_enabled: true,
            context_menu_enabled: true,
            font_size: 0.,
            font_weight: 400.,
            font_family: String::new(),
            centred: false,
            right_aligned: false,
            text_margins: None,
            frame_visible: true,
            fades_when_disabled: true,
            caret_width: 0.,
            cursor_flash_time: 1000,
            select_by_mouse: true,
            text_color: None,
            placeholder_color: None,
            selection_color: None,
            selected_text_color: None,
        }
    }
    pub fn text(&self) -> &str {
        self.edit.text()
    }
    pub fn revision(&self) -> u64 {
        self.edit.revision()
    }
    pub fn set_text(&mut self, s: impl Into<String>) -> bool {
        let s = s.into();
        if s == self.text() {
            return false;
        }
        self.edit.set_text(s);
        self.cancel_composition();
        true
    }
    pub fn cursor_position(&self) -> usize {
        self.edit.cursor()
    }
    pub fn anchor(&self) -> usize {
        self.edit.anchor()
    }
    pub fn selection(&self) -> Range<usize> {
        self.edit.selection()
    }
    pub fn selected_text(&self) -> &str {
        self.edit.selected_text()
    }
    pub fn set_cursor(&mut self, p: usize, keep: bool) {
        self.cancel_composition();
        self.edit.set_cursor(p, keep);
    }
    pub fn select(&mut self, a: usize, c: usize) {
        self.cancel_composition();
        self.edit.select(a, c);
    }
    pub fn select_all(&mut self) {
        self.select(0, self.text().len());
    }
    pub fn word_at(&self, p: usize) -> Range<usize> {
        self.edit.word_at(p)
    }
    pub fn set_echo_mode(&mut self, mode: EchoMode) {
        self.cancel_composition();
        self.echo = mode;
    }
    pub fn echo_mode(&self) -> EchoMode {
        self.echo
    }
    pub fn set_password_character(&mut self, s: &str) {
        self.password_character = if s.is_empty() { "•".into() } else { s.into() };
    }
    pub fn set_validator(&mut self, v: Option<Validator>) {
        self.validator = v;
    }
    pub fn editable(&self) -> bool {
        self.enabled && !self.read_only
    }
    /// Byte-based Cutefish input state. Password-echo, disabled and read-only
    /// fields never expose surrounding text to an input method.
    pub fn text_input_state(
        &self,
        cursor_rectangle: super::geometry::RectF,
    ) -> Option<super::event::TextInputState> {
        if !self.accepts_ime() {
            return None;
        }
        let snippet = super::surrounding_text::surrounding_text(
            self.text(),
            self.cursor_position(),
            self.anchor(),
        );
        Some(super::event::TextInputState {
            surrounding_text: snippet.text.into(),
            cursor: snippet.cursor,
            anchor: snippet.anchor,
            cursor_rectangle,
            purpose: self.input_purpose,
            hints: self.input_hints,
        })
    }
    /// GPUI has no secure input-purpose/hint transport. Rather than expose
    /// surrounding text to a non-secure input method, use the same raw key
    /// path already used by an obscured password field.
    pub fn private_input(&self) -> bool {
        self.echo == EchoMode::Password
            || self.input_purpose == super::event::TextPurpose::Password
            || self.input_hints
                & (super::event::HIDDEN_TEXT_HINT | super::event::SENSITIVE_DATA_HINT)
                != 0
    }
    pub fn accepts_ime(&self) -> bool {
        self.editable() && !self.private_input()
    }
    pub fn copy(&self) -> Option<String> {
        (self.enabled
            && self.clipboard_enabled
            && self.echo == EchoMode::Normal
            && self.edit.has_selection())
        .then(|| self.selected_text().to_owned())
    }
    pub fn cut(&mut self) -> Option<String> {
        if !self.editable() {
            return None;
        }
        let s = self.copy()?;
        self.delete(true, false);
        Some(s)
    }
    fn normalize(&self, s: &str) -> String {
        if self.multiline {
            s.to_owned()
        } else {
            single_line(s)
        }
    }
    pub fn paste(&mut self, s: &str) -> bool {
        if !self.clipboard_enabled || s.is_empty() {
            return false;
        }
        let pasted = if self.multiline {
            s.replace('\r', "")
        } else {
            single_line(s)
        };
        self.insert(&pasted, false)
    }
    fn edited(&mut self, f: impl FnOnce(&mut EditableText)) {
        let previous = self.validator.as_ref().map(|_| self.edit.clone());
        let revision = self.revision();
        f(&mut self.edit);
        if self.revision() != revision
            && let (Some(v), Some(prev)) = (&self.validator, previous)
            && !v(self.text())
        {
            self.edit = prev;
        }
    }
    pub fn insert(&mut self, s: &str, typing: bool) -> bool {
        if !self.editable() {
            return false;
        }
        self.cancel_composition();
        let rev = self.revision();
        let max = self.maximum_length;
        self.edited(|e| e.insert(s, typing, max));
        self.revision() != rev
    }
    pub fn move_cursor(&mut self, m: Movement, word: bool, extend: bool) {
        let p = self.cursor_position();
        let r = self.selection();
        let password = self.echo == EchoMode::Password;
        let position = match m {
            Movement::Home => 0,
            Movement::End => self.text().len(),
            Movement::Left if !extend && !word && !r.is_empty() => r.start,
            Movement::Right if !extend && !word && !r.is_empty() => r.end,
            Movement::Left if word && password => 0,
            Movement::Right if word && password => self.text().len(),
            Movement::Left if word => self.edit.previous_word_start(p),
            Movement::Right if word => self.edit.next_word_end(p),
            Movement::Left => self.edit.previous_grapheme(p),
            Movement::Right => self.edit.next_grapheme(p),
        };
        self.set_cursor(position, extend);
    }
    pub fn delete(&mut self, backward: bool, word: bool) -> bool {
        if !self.editable() {
            return false;
        }
        self.cancel_composition();
        let rev = self.revision();
        let password = self.echo == EchoMode::Password;
        self.edited(|e| {
            if word && password && !e.has_selection() {
                if backward {
                    e.erase(0, e.cursor())
                } else {
                    e.erase(e.cursor(), e.text().len())
                }
            } else if backward {
                e.delete_backward(word)
            } else {
                e.delete_forward(word)
            }
        });
        rev != self.revision()
    }
    /// The original menu uses the undo stack to choose its enabled state.
    /// The actual edit methods still enforce read-only/password rules.
    pub(crate) fn can_undo(&self) -> bool {
        self.edit.can_undo()
    }
    pub(crate) fn can_redo(&self) -> bool {
        self.edit.can_redo()
    }
    pub fn undo(&mut self) -> bool {
        if !self.editable() || self.echo == EchoMode::Password {
            return false;
        }
        self.cancel_composition();
        let r = self.revision();
        self.edited(|e| e.undo());
        r != self.revision()
    }
    pub fn redo(&mut self) -> bool {
        if !self.editable() || self.echo == EchoMode::Password {
            return false;
        }
        self.cancel_composition();
        let r = self.revision();
        self.edited(|e| e.redo());
        r != self.revision()
    }
    pub fn preedit(&self) -> &str {
        self.marked.as_ref().map_or("", |m| &m.text)
    }
    pub fn cancel_composition(&mut self) {
        self.marked = None;
    }
    pub fn display_text(&self) -> String {
        if self.echo == EchoMode::Password {
            use icu_segmenter::GraphemeClusterSegmenter;
            return self.password_character.repeat(
                GraphemeClusterSegmenter::new()
                    .segment_str(self.text())
                    .count()
                    .saturating_sub(1),
            );
        }
        let mut s = self.text().to_string();
        if let Some(m) = &self.marked {
            s.replace_range(m.replaced.clone(), &m.text);
        }
        s
    }
    fn display_offset(&self, p: usize) -> usize {
        let p = self.edit.snapped(p);
        if self.echo == EchoMode::Password {
            use icu_segmenter::GraphemeClusterSegmenter;
            return GraphemeClusterSegmenter::new()
                .segment_str(&self.text()[..p])
                .count()
                .saturating_sub(1)
                * self.password_character.len();
        }
        if let Some(m) = &self.marked
            && p > m.replaced.start
        {
            return m.replaced.start + m.text.len() + p.saturating_sub(m.replaced.end);
        }
        p
    }
    pub(crate) fn field_offset(&self, display_byte: usize) -> usize {
        let p = display_byte;
        if self.echo == EchoMode::Password {
            use icu_segmenter::GraphemeClusterSegmenter;
            return GraphemeClusterSegmenter::new()
                .segment_str(self.text())
                .nth(p / self.password_character.len())
                .unwrap_or(self.text().len());
        }
        if let Some(m) = &self.marked
            && p > m.replaced.start
        {
            let end = m.replaced.start + m.text.len();
            return if p >= end {
                m.replaced.end + p - end
            } else {
                m.replaced.start
            };
        }
        p
    }
    pub fn display_selection(&self) -> Range<usize> {
        if let Some(m) = &self.marked {
            return m.replaced.start + m.selected.start..m.replaced.start + m.selected.end;
        }
        let r = self.selection();
        self.display_offset(r.start)..self.display_offset(r.end)
    }
    pub fn display_caret(&self) -> usize {
        self.marked.as_ref().map_or_else(
            || self.display_offset(self.cursor_position()),
            |m| m.replaced.start + m.selected.start,
        )
    }
    pub fn marked_bytes(&self) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|m| m.replaced.start..m.replaced.start + m.text.len())
    }
    fn replacement(&self, range: Option<Range<usize>>) -> Range<usize> {
        if let Some(range) = range {
            let s = self.display_text();
            let bytes = utf8_range(&s, range);
            let start = self.edit.snapped(self.field_offset(bytes.start));
            let end = self.edit.snapped(self.field_offset(bytes.end));
            start.min(end)..start.max(end)
        } else {
            self.marked
                .as_ref()
                .map_or_else(|| self.selection(), |m| m.replaced.clone())
        }
    }
    pub fn set_marked(
        &mut self,
        range: Option<Range<usize>>,
        s: &str,
        selection_utf16: Option<Range<usize>>,
    ) {
        if !self.accepts_ime() {
            return;
        }
        if s.is_empty() {
            self.cancel_composition();
            return;
        }
        let replaced = self.replacement(range);
        let s = self.normalize(s);
        let selected = selection_utf16
            .map(|r| utf8_range(&s, r))
            .unwrap_or(s.len()..s.len());
        self.marked = Some(Marked {
            replaced,
            text: s,
            selected,
        });
    }
    pub fn commit_ime(&mut self, range: Option<Range<usize>>, s: &str) -> bool {
        if !self.accepts_ime() {
            return false;
        }
        let r = self.replacement(range);
        self.cancel_composition();
        let max = self.maximum_length;
        let rev = self.revision();
        let s = self.normalize(s);
        self.edited(|e| {
            if e.selection() != r {
                e.select(r.start, r.end);
            }
            e.insert(&s, true, max);
        });
        rev != self.revision()
    }
}
pub(crate) fn single_line(s: &str) -> String {
    s.replace('\n', " ").replace('\r', "")
}
pub(crate) fn utf8_range(s: &str, r: Range<usize>) -> Range<usize> {
    let at = |i: usize| {
        let mut units = 0;
        for (b, c) in s.char_indices() {
            if units >= i {
                return b;
            }
            units += c.len_utf16();
        }
        s.len()
    };
    let a = at(r.start);
    a..at(r.end).max(a)
}
#[cfg(feature = "gpui-fast")]
pub(crate) fn utf16_at(s: &str, p: usize) -> usize {
    let mut p = p.min(s.len());
    while !s.is_char_boundary(p) {
        p -= 1;
    }
    s[..p].encode_utf16().count()
}
