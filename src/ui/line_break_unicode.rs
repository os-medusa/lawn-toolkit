// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Code-unit soft break override from the LineBreakUnicode wrapper in
//! ui/line_breaks.cpp. ICU keeps its hard breaks and both boundary flags.
//! Native GPUI shaping and the other ICU services do not need a Skia adapter.
use super::line_breaks::line_breaks;
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct CodeUnitFlags {
    pub soft_line_break_before: bool,
    pub hard_line_break_before: bool,
}
fn adjust(breaks: &[bool], offsets: &[usize], flags: &mut [CodeUnitFlags]) {
    let last = *offsets.last().unwrap_or(&0);
    for f in flags.iter_mut().take(last).skip(1) {
        f.soft_line_break_before = false;
    }
    for i in 1..breaks.len().saturating_sub(1) {
        let n = offsets[i];
        if breaks[i]
            && n != offsets[i - 1]
            && let Some(f) = flags.get_mut(n)
            && !f.hard_line_break_before
        {
            f.soft_line_break_before = true;
        }
    }
}
/// Offsets (and flags) are UTF-8 bytes, including the end if supplied.
pub fn apply_utf8(text: &str, flags: &mut [CodeUnitFlags]) {
    let mut offsets = Vec::with_capacity(text.len() + 1);
    for (i, c) in text.char_indices() {
        offsets.extend(std::iter::repeat_n(i, c.len_utf16()));
    }
    offsets.push(text.len());
    adjust(&line_breaks(text), &offsets, flags);
}
/// Offsets (and flags) are UTF-16 code units. Invalid scalars are treated as U+FFFD.
pub fn apply_utf16(units: &[u16], flags: &mut [CodeUnitFlags]) {
    let text = String::from_utf16_lossy(units);
    let indices = (0..=units.len()).collect::<Vec<_>>();
    adjust(&line_breaks(&text), &indices, flags);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_flags_only_replace_internal_soft_breaks() {
        let s = "🙂 hi\nword";
        let mut flags = vec![
            CodeUnitFlags {
                soft_line_break_before: true,
                hard_line_break_before: false
            };
            s.len() + 1
        ];
        flags[8].hard_line_break_before = true;
        apply_utf8(s, &mut flags);
        assert!(flags[0].soft_line_break_before && flags[s.len()].soft_line_break_before);
        assert!(flags[5].soft_line_break_before);
        assert!(!flags[1].soft_line_break_before);
        assert!(flags[8].hard_line_break_before && !flags[8].soft_line_break_before);
        let u = s.encode_utf16().collect::<Vec<_>>();
        let mut f = vec![CodeUnitFlags::default(); u.len() + 1];
        apply_utf16(&u, &mut f);
        assert!(f[3].soft_line_break_before);
        assert!(!f[1].soft_line_break_before);
    }
}
