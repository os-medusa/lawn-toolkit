//! Editing operations from ui/editable_text.cpp. All positions are UTF-8 byte offsets.
use icu_segmenter::{GraphemeClusterSegmenter, WordSegmenter};
use std::ops::Range;

const HISTORY_LIMIT: usize = 100;
#[derive(Clone, Default)]
struct State {
    text: String,
    cursor: usize,
    anchor: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edit {
    None,
    Typing,
    Other,
}

#[derive(Clone)]
pub struct EditableText {
    current: State,
    revision: u64,
    graphemes: Vec<usize>,
    words: Vec<usize>,
    history: Vec<State>,
    undo_index: usize,
    last_edit: Edit,
}
impl Default for EditableText {
    fn default() -> Self {
        Self {
            current: State::default(),
            revision: 0,
            graphemes: vec![0],
            words: vec![0],
            history: vec![State::default()],
            undo_index: 0,
            last_edit: Edit::None,
        }
    }
}
impl EditableText {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn text(&self) -> &str {
        &self.current.text
    }
    pub fn cursor(&self) -> usize {
        self.current.cursor
    }
    pub fn anchor(&self) -> usize {
        self.current.anchor
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn set_text(&mut self, text: String) {
        let end = text.len();
        self.current = State {
            text,
            cursor: end,
            anchor: end,
        };
        self.revision += 1;
        self.update_boundaries();
        self.history = vec![self.current.clone()];
        self.undo_index = 0;
        self.last_edit = Edit::None;
    }
    pub fn selection_start(&self) -> usize {
        self.cursor().min(self.anchor())
    }
    pub fn selection_end(&self) -> usize {
        self.cursor().max(self.anchor())
    }
    pub fn selection(&self) -> Range<usize> {
        self.selection_start()..self.selection_end()
    }
    pub fn selected_text(&self) -> &str {
        &self.text()[self.selection()]
    }
    pub fn has_selection(&self) -> bool {
        self.cursor() != self.anchor()
    }
    pub fn snapped(&self, p: usize) -> usize {
        let n = self.graphemes.partition_point(|&x| x <= p);
        self.graphemes[n - 1]
    }
    pub fn set_cursor(&mut self, p: usize, keep_anchor: bool) {
        self.current.cursor = self.snapped(p);
        if !keep_anchor {
            self.current.anchor = self.cursor();
        }
        self.last_edit = Edit::None;
    }
    pub fn select(&mut self, anchor: usize, cursor: usize) {
        self.current.anchor = self.snapped(anchor);
        self.set_cursor(cursor, true);
    }
    pub fn select_all(&mut self) {
        self.select(0, self.text().len());
    }
    pub fn previous_grapheme(&self, p: usize) -> usize {
        self.snapped(p.saturating_sub(1))
    }
    pub fn next_grapheme(&self, p: usize) -> usize {
        self.graphemes
            .get(self.graphemes.partition_point(|&x| x <= p))
            .copied()
            .unwrap_or(self.text().len())
    }
    fn is_space_at(&self, p: usize) -> bool {
        self.text()
            .get(p..)
            .and_then(|s| s.chars().next())
            .is_some_and(char::is_whitespace)
    }
    pub fn previous_word_start(&self, p: usize) -> usize {
        let mut p = self.snapped(p);
        while p > 0 && self.is_space_at(self.previous_grapheme(p)) {
            p = self.previous_grapheme(p);
        }
        while p > 0 {
            p = self.previous_grapheme(p);
            if self.words.binary_search(&p).is_ok() {
                break;
            }
        }
        p
    }
    pub fn next_word_end(&self, p: usize) -> usize {
        let mut p = self.snapped(p);
        while p < self.text().len() && self.is_space_at(p) {
            p = self.next_grapheme(p);
        }
        while p < self.text().len() {
            p = self.next_grapheme(p);
            if self.words.binary_search(&p).is_ok() {
                break;
            }
        }
        p
    }
    pub fn word_at(&self, p: usize) -> Range<usize> {
        let mut p = self.snapped(p);
        if p == self.text().len() && p > 0 {
            p = self.previous_grapheme(p);
        }
        let (mut a, mut b) = (p, self.next_grapheme(p));
        while a > 0 && self.words.binary_search(&a).is_err() {
            a = self.previous_grapheme(a);
        }
        while b < self.text().len() && self.words.binary_search(&b).is_err() {
            b = self.next_grapheme(b);
        }
        a..b
    }
    pub fn insert(&mut self, s: &str, typing: bool, maximum: usize) {
        self.replace(
            self.selection(),
            s,
            if typing { Edit::Typing } else { Edit::Other },
            maximum,
        );
    }
    pub fn erase(&mut self, a: usize, b: usize) {
        let a = self.snapped(a);
        let b = self.snapped(b);
        self.replace(a.min(b)..a.max(b), "", Edit::Other, 0);
    }
    pub fn delete_backward(&mut self, word: bool) {
        let s = self.selection();
        if !s.is_empty() {
            self.erase(s.start, s.end);
            return;
        }
        let c = self.cursor();
        self.erase(
            if word {
                self.previous_word_start(c)
            } else {
                self.previous_grapheme(c)
            },
            c,
        );
    }
    pub fn delete_forward(&mut self, word: bool) {
        let s = self.selection();
        if !s.is_empty() {
            self.erase(s.start, s.end);
            return;
        }
        let c = self.cursor();
        self.erase(
            c,
            if word {
                self.next_word_end(c)
            } else {
                self.next_grapheme(c)
            },
        );
    }
    fn replace(&mut self, range: Range<usize>, mut s: &str, edit: Edit, maximum: usize) {
        if maximum > 0 {
            let kept = self.text().encode_utf16().count()
                - self.text()[range.clone()].encode_utf16().count();
            let room = maximum.saturating_sub(kept);
            if s.encode_utf16().count() > room {
                let mut fits = 0;
                let mut used = 0;
                for ch in s.chars() {
                    if used + ch.len_utf16() > room {
                        break;
                    }
                    used += ch.len_utf16();
                    fits += ch.len_utf8();
                }
                let end = GraphemeClusterSegmenter::new()
                    .segment_str(s)
                    .take_while(|&p| p <= fits)
                    .last()
                    .unwrap_or(0);
                s = &s[..end];
            }
        }
        if range.is_empty() && s.is_empty() {
            return;
        }
        let cursor = range.start + s.len();
        self.current.text.replace_range(range, s);
        self.revision += 1;
        self.update_boundaries();
        // Replacing text can join the two adjacent graphemes, so the
        // insertion endpoint may no longer be a valid caret boundary.
        // Move to the end of the resulting cluster rather than leaving
        // a cursor that subsequent navigation and deletion cannot use.
        let next = self.graphemes.partition_point(|&p| p < cursor);
        self.current.cursor = self.graphemes[next];
        self.current.anchor = self.cursor();
        self.history.truncate(self.undo_index + 1);
        if edit == Edit::Typing && self.last_edit == Edit::Typing && self.undo_index > 0 {
            self.history[self.undo_index] = self.current.clone();
        } else {
            self.history.push(self.current.clone());
            self.undo_index += 1;
            if self.history.len() > HISTORY_LIMIT {
                self.history.remove(0);
                self.undo_index -= 1;
            }
        }
        self.last_edit = edit;
    }
    fn update_boundaries(&mut self) {
        self.graphemes = GraphemeClusterSegmenter::new()
            .segment_str(self.text())
            .collect();
        self.words = WordSegmenter::new_dictionary(Default::default())
            .segment_str(self.text())
            .collect();
    }
    pub fn can_undo(&self) -> bool {
        self.undo_index > 0
    }
    pub fn can_redo(&self) -> bool {
        self.undo_index + 1 < self.history.len()
    }
    pub fn undo(&mut self) {
        if self.can_undo() {
            self.undo_index -= 1;
            self.restore_history();
        }
    }
    pub fn redo(&mut self) {
        if self.can_redo() {
            self.undo_index += 1;
            self.restore_history();
        }
    }
    fn restore_history(&mut self) {
        self.current = self.history[self.undo_index].clone();
        self.revision += 1;
        self.update_boundaries();
        self.last_edit = Edit::None;
    }
}
