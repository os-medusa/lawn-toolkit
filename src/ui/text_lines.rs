// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Line-start algorithm adapted from text_lines.cpp. GPUI supplies glyph
//! advances; Skia's per-glyph right-bearing corrections do not apply.
use super::{line_breaks::break_attributes, text_area::WrapMode};
use icu_segmenter::GraphemeClusterSegmenter;
use std::ops::Range;
#[derive(Clone, Copy)]
struct Cluster {
    start: usize,
    advance: f32,
    space: bool,
    line_break: bool,
}
fn layout_line(clusters: &[Cluster], from: usize, width: f32, anywhere: bool) -> (usize, f32) {
    let (mut line_width, mut line_len) = (0., 0);
    let (mut spaces, mut spaces_width) = (0, 0.);
    let mut i = from;
    while i < clusters.len() {
        if clusters[i].space {
            while i < clusters.len() && clusters[i].space {
                spaces += 1;
                spaces_width += clusters[i].advance;
                i += 1
            }
            continue;
        }
        if spaces_width > width {
            break;
        }
        let start = i;
        let mut word_width = 0.;
        loop {
            word_width += clusters[i].advance;
            i += 1;
            if i == clusters.len() || anywhere || clusters[i].space || clusters[i].line_break {
                break;
            }
        }
        if line_len > 0 && line_width + word_width + spaces_width > width {
            break;
        }
        line_width += spaces_width + word_width;
        line_len += spaces + i - start;
        spaces = 0;
        spaces_width = 0.;
    }
    ((from + line_len + spaces).max(from + 1), line_width)
}
/// Input is a single hard line. Advances are logical pixel widths, one per
/// grapheme (shaped by the caller). Ranges never split an emoji/combining mark.
pub fn wrap_line(
    text: &str,
    width: f32,
    mode: WrapMode,
    advance: impl Fn(Range<usize>) -> f32,
) -> Vec<Range<usize>> {
    if mode == WrapMode::NoWrap || text.is_empty() {
        return std::iter::once(0..text.len()).collect();
    }
    let attrs = break_attributes(text);
    let mut pos = 0;
    let stops: Vec<_> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    let clusters: Vec<_> = stops
        .windows(2)
        .map(|range| {
            let r = range[0]..range[1];
            let start = r.start;
            let units = text[r.clone()].encode_utf16().count();
            let result = Cluster {
                start,
                advance: advance(r),
                space: attrs.breakable_space[pos],
                line_break: attrs.line_break[pos],
            };
            pos += units;
            result
        })
        .collect();
    let mut from = 0;
    let mut out = Vec::new();
    while from < clusters.len() {
        let (mut next, w) = layout_line(
            &clusters,
            from,
            width.max(0.),
            mode == WrapMode::WrapAnywhere,
        );
        if mode == WrapMode::Wrap && w > width {
            next = layout_line(&clusters, from, width.max(0.), true).0
        }
        out.push(clusters[from].start..clusters.get(next).map_or(text.len(), |c| c.start));
        from = next;
    }
    out
}
/// UTF-8 content ranges, not including explicit line separators. A final
/// separator creates an additional empty line.
pub fn hard_lines(s: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut start = 0;
    s.split(['\n', '\u{2028}', '\u{2029}']).map(move |line| {
        let end = start + line.len();
        let r = start..end;
        start = end + s[end..].chars().next().map_or(0, char::len_utf8);
        r
    })
}
