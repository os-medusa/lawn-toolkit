// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! text-input-v3's 4000-byte surrounding text window. GPUI's platform handler
//! takes arbitrary UTF-16 ranges; only a direct Wayland client needs to clip.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SurroundingText<'a> {
    pub text: &'a str,
    pub cursor: usize,
    pub anchor: usize,
}
pub fn surrounding_text(text: &str, cursor: usize, anchor: usize) -> SurroundingText<'_> {
    let first = cursor.min(anchor);
    let last = cursor.max(anchor);
    if !text.is_char_boundary(first) || !text.is_char_boundary(last) || last - first > 4000 {
        return Default::default();
    }
    let mut start = 0;
    let mut end = text.len();
    if end > 4000 {
        let pad = (4000 - (last - first)) / 2;
        start = first.saturating_sub(pad).min(end - 4000);
        end = start + 4000;
        while !text.is_char_boundary(start) {
            start += 1
        }
        while !text.is_char_boundary(end) {
            end -= 1
        }
    }
    SurroundingText {
        text: &text[start..end],
        cursor: cursor - start,
        anchor: anchor - start,
    }
}
