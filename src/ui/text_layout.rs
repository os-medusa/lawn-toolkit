// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! App-facing paragraph API using GPUI's native glyph runs. The caller sets
//! each line's own width and position; painting reuses what was shaped.
pub use super::glyph_run::FontSpec;
use super::{geometry::Color, line_breaks::line_breaks, text_context::pixel_size, theme::Theme};
use gpui::{
    App, Font, FontStyle, FontWeight, Hsla, Pixels, Point, Rgba, ShapedLine, TextAlign, TextRun,
    UnderlineStyle, Window, point, px,
};
use icu_segmenter::GraphemeClusterSegmenter;
use std::ops::Range;
pub fn system_fixed_font(t: &Theme) -> FontSpec {
    FontSpec {
        family: if t.fixed_font_family.is_empty() {
            "Noto Mono".into()
        } else {
            t.fixed_font_family.clone()
        },
        point_size: t.font_point_size,
        ..Default::default()
    }
}
#[derive(Clone, Default, Debug)]
pub struct TextFormatRange {
    pub start: usize,
    pub length: usize,
    pub color: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Wrap {
    #[default]
    None,
    WordOrAnywhere,
}
#[derive(Debug, Clone)]
pub struct Line {
    pub text_start: usize,
    pub text_length: usize,
    pub natural_text_width: Pixels,
    pub width: Pixels,
    pub position: Point<Pixels>,
    pub ascent: Pixels,
    pub descent: Pixels,
}
struct Fragment {
    x: Pixels,
    line: ShapedLine,
}
struct Laid {
    line: Line,
    next: usize,
    fragments: Vec<Fragment>,
    stops: Vec<(usize, Pixels)>,
}
struct Cluster {
    r: Range<usize>,
    width: Pixels,
    space: bool,
    tab: bool,
    separator: bool,
    break_before: bool,
}
pub struct TextLayout {
    text: String,
    font: FontSpec,
    native: Option<Font>,
    formats: Vec<TextFormatRange>,
    default_color: Color,
    wrap: Wrap,
    tab: Pixels,
    letter_spacing: f32,
    prepared: bool,
    clusters: Vec<Cluster>,
    space_advance: Pixels,
    lines: Vec<Laid>,
    active: usize,
    next: usize,
}
impl TextLayout {
    pub fn new(text: impl Into<String>, font: FontSpec) -> Self {
        Self {
            text: text.into(),
            font,
            native: None,
            formats: Vec::new(),
            default_color: Color::rgb(0),
            wrap: Wrap::None,
            tab: px(0.),
            letter_spacing: 0.,
            prepared: false,
            clusters: vec![],
            space_advance: px(0.),
            lines: vec![],
            active: 0,
            next: 0,
        }
    }
    fn reset(&mut self) {
        self.prepared = false;
        self.lines.clear();
        self.active = 0;
        self.next = 0;
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text != self.text {
            self.text = text;
            self.reset()
        }
    }
    pub fn set_font(&mut self, f: FontSpec) {
        if self.font != f {
            self.native = None;
            self.font = f;
            self.reset()
        }
    }
    pub fn set_formats(&mut self, r: Vec<TextFormatRange>) {
        self.formats = r;
        self.reset()
    }
    pub fn set_default_color(&mut self, c: Color) {
        if self.default_color != c {
            self.default_color = c;
            self.reset()
        }
    }
    pub fn set_wrap(&mut self, w: Wrap) {
        if w != self.wrap {
            self.wrap = w;
            self.lines.clear();
            self.active = 0;
            self.next = 0
        }
    }
    pub fn set_tab_stop_distance(&mut self, p: Pixels) {
        if p != self.tab {
            self.tab = p;
            self.lines.clear();
            self.active = 0;
            self.next = 0
        }
    }
    /// Additional advance after each shaped glyph in ems. Native shaping,
    /// kerning and the font backend's paint order are preserved.
    pub fn set_letter_spacing(&mut self, ems: f32) {
        if ems.is_finite() && ems != self.letter_spacing {
            self.letter_spacing = ems;
            self.reset()
        }
    }
    fn font_size(&self) -> Pixels {
        px(pixel_size(self.font.point_size * 96. / 72.).max(1.) as f32)
    }
    /// For locale-aware or application-loaded font selection (e.g. the
    /// descriptor from TextContext::native_fallback_for). None returns to
    /// standard GPUI window/font selection.
    pub fn set_native_font(&mut self, font: Option<Font>) {
        if font != self.native {
            self.native = font;
            self.reset();
        }
    }
    fn font(&self, w: &Window) -> Font {
        if let Some(f) = &self.native {
            return f.clone();
        }
        let mut f = if self.font.family.is_empty() {
            w.text_style().font()
        } else {
            gpui::font(self.font.family.clone())
        };
        f.weight = if self.font.bold {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        };
        if self.font.italic {
            f.style = FontStyle::Italic
        }
        f
    }
    fn runs(&self, range: Range<usize>, w: &Window) -> Vec<TextRun> {
        let mut stops = vec![range.start, range.end];
        for r in &self.formats {
            for pos in [r.start, r.start.saturating_add(r.length)] {
                if range.contains(&pos) && self.text.is_char_boundary(pos) {
                    stops.push(pos)
                }
            }
        }
        stops.sort_unstable();
        stops.dedup();
        let base = self.font(w);
        stops
            .windows(2)
            .map(|r| {
                let mut f = base.clone();
                let fmt = self
                    .formats
                    .iter()
                    .rev()
                    .find(|s| s.start <= r[0] && r[0] < s.start.saturating_add(s.length));
                let mut color = self.default_color;
                if let Some(s) = fmt {
                    if s.bold {
                        f.weight = FontWeight::BOLD
                    }
                    if s.italic {
                        f.style = FontStyle::Italic
                    }
                    if let Some(c) = s.color {
                        color = c
                    }
                }
                let color: Hsla = Rgba::from(color).into();
                TextRun {
                    len: r[1] - r[0],
                    font: f,
                    color,
                    underline: fmt.and_then(|s| {
                        s.underline.then_some(UnderlineStyle {
                            thickness: px(1.),
                            color: Some(color),
                            wavy: false,
                        })
                    }),
                    ..Default::default()
                }
            })
            .collect()
    }
    fn shape(&self, r: Range<usize>, w: &Window) -> ShapedLine {
        let mut shaped = w.text_system().shape_line(
            self.text[r.clone()].to_owned().into(),
            self.font_size(),
            &self.runs(r, w),
            None,
        );
        if self.letter_spacing != 0. {
            // Don't mutate the GPUI cache: retain its glyph IDs, clusters
            // and decoration runs, and change only the output pen positions.
            let mut l = gpui::LineLayout {
                font_size: shaped.font_size,
                width: shaped.width(),
                ascent: shaped.ascent,
                descent: shaped.descent,
                len: shaped.len(),
                runs: Vec::with_capacity(shaped.runs.len()),
            };
            let spacing = self.font_size() * self.letter_spacing;
            let mut n = 0usize;
            for run in &shaped.runs {
                let glyphs = run
                    .glyphs
                    .iter()
                    .cloned()
                    .map(|mut g| {
                        g.position.x += spacing * n as f32;
                        n += 1;
                        g
                    })
                    .collect::<Vec<_>>();
                l.runs.push(gpui::ShapedRun {
                    font_id: run.font_id,
                    glyphs: gpui::ShapedGlyphs::from_vec(glyphs),
                });
            }
            l.width += spacing * n as f32;
            *shaped = std::sync::Arc::new(l);
        }
        shaped
    }
    pub fn begin_layout(&mut self, w: &Window) {
        self.active = 0;
        self.next = 0;
        if self.prepared {
            return;
        }
        let font = self.font(w);
        let space = TextRun {
            len: 1,
            font,
            ..Default::default()
        };
        self.space_advance = w
            .text_system()
            .shape_line(" ".into(), self.font_size(), &[space], None)
            .width();
        let mut advances = vec![0.; self.text.len() + 1];
        let mut pos = 0;
        for s in self.text.split(['\n', '\t', '\u{2028}', '\u{2029}']) {
            let end = pos + s.len();
            if !s.is_empty() {
                let line = self.shape(pos..end, w);
                let mut glyphs = line.runs.iter().flat_map(|r| r.glyphs.iter()).peekable();
                while let Some(g) = glyphs.next() {
                    let to = glyphs.peek().map_or(line.width(), |n| n.position.x);
                    if g.index < s.len() {
                        advances[pos + g.index + 1] += f32::from(to - g.position.x)
                    }
                }
            }
            pos = end + self.text[end..].chars().next().map_or(0, char::len_utf8)
        }
        for i in 1..advances.len() {
            advances[i] += advances[i - 1]
        }
        let br = line_breaks(&self.text);
        let mut u = 0;
        let stops = GraphemeClusterSegmenter::new()
            .segment_str(&self.text)
            .collect::<Vec<_>>();
        self.clusters = stops
            .windows(2)
            .map(|r| {
                let s = &self.text[r[0]..r[1]];
                let c = Cluster {
                    r: r[0]..r[1],
                    width: px(advances[r[1]] - advances[r[0]]),
                    space: s.chars().next().is_some_and(|c| {
                        c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}')
                    }),
                    tab: s == "\t",
                    separator: matches!(s, "\n" | "\r\n" | "\u{2028}" | "\u{2029}"),
                    break_before: br[u],
                };
                u += s.encode_utf16().count();
                c
            })
            .collect();
        self.prepared = true;
    }
    fn advance(&self, c: &Cluster, x: Pixels) -> Pixels {
        if c.tab {
            let stop = if self.tab > px(0.) {
                self.tab
            } else {
                self.space_advance * 8.
            };
            if stop <= px(0.) {
                px(0.)
            } else {
                stop * ((f32::from(x) / f32::from(stop) + 1e-9).floor() + 1.) - x
            }
        } else {
            c.width
        }
    }
    pub fn create_line(
        &mut self,
        width: Pixels,
        position: Point<Pixels>,
        w: &Window,
    ) -> Option<usize> {
        if !self.prepared {
            self.begin_layout(w)
        }
        let first = self.next;
        let complete = first >= self.clusters.len();
        if complete && !(self.clusters.is_empty() && self.active == 0) {
            return None;
        }
        if let Some(prev) = self.lines.get_mut(self.active)
            && prev.line.width == width
        {
            prev.line.position = position;
            self.next = prev.next;
            let i = self.active;
            self.active += 1;
            return Some(i);
        }
        self.lines.truncate(self.active);
        let mut x = px(0.);
        let mut next = first;
        let mut last_break = first;
        for k in first..self.clusters.len() {
            let c = &self.clusters[k];
            let dx = self.advance(c, x);
            if k > first && c.break_before {
                last_break = k
            }
            if self.wrap == Wrap::WordOrAnywhere
                && k > first
                && !c.space
                && x + dx > width + px(1e-6)
            {
                next = if last_break > first { last_break } else { k };
                break;
            }
            x += dx;
            next = k + 1;
            if c.separator {
                break;
            }
        }
        let start = self.clusters.get(first).map_or(0, |c| c.r.start);
        let end = if next > first {
            self.clusters[next - 1].r.end
        } else {
            start
        };
        let mut line = Line {
            text_start: start,
            text_length: end - start,
            natural_text_width: px(0.),
            width,
            position,
            ascent: px(0.),
            descent: px(0.),
        };
        let font = w.text_system().resolve_font(&self.font(w));
        line.ascent = w.text_system().ascent(font, self.font_size()).abs();
        line.descent = w.text_system().descent(font, self.font_size()).abs();
        let mut fragments = Vec::new();
        let mut stops: Vec<(usize, Pixels)> = vec![];
        let mut i = first;
        let mut x = px(0.);
        while i < next {
            let c = &self.clusters[i];
            if c.tab || c.separator {
                stops.push((c.r.start, x));
                x += self.advance(c, x);
                stops.push((c.r.end, x));
                i += 1;
                continue;
            }
            let j = i;
            while i < next && !self.clusters[i].tab && !self.clusters[i].separator {
                i += 1
            }
            let r = self.clusters[j].r.start..self.clusters[i - 1].r.end;
            let shaped = self.shape(r.clone(), w);
            line.ascent = line.ascent.max(shaped.ascent.abs());
            line.descent = line.descent.max(shaped.descent.abs());
            // Native glyphs are stored in visual order but point into logical
            // UTF-8. Preserve the previous logical cluster's trailing edge
            // at a change in paragraph direction, as the original does.
            let slice = &self.text[r.clone()];
            let mut visual = shaped
                .runs
                .iter()
                .flat_map(|run| run.glyphs.iter())
                .peekable();
            let mut groups = std::collections::BTreeMap::<usize, (Pixels, Pixels)>::new();
            while let Some(g) = visual.next() {
                let begin = g.position.x;
                let end = visual.peek().map_or(shaped.width(), |n| n.position.x);
                let cluster = self.clusters[j..i]
                    .partition_point(|c| c.r.start <= r.start + g.index)
                    .saturating_sub(1);
                let group_start = self.clusters[j + cluster].r.start - r.start;
                let e = groups
                    .entry(group_start)
                    .or_insert((begin.min(end), begin.max(end)));
                e.0 = e.0.min(begin).min(end);
                e.1 = e.1.max(begin).max(end);
            }
            let groups = groups.into_iter().collect::<Vec<_>>();
            let levels = (!slice.is_ascii()).then(|| unicode_bidi::BidiInfo::new(slice, None));
            let mut k = j;
            for (n, &(start, (left, right))) in groups.iter().enumerate() {
                let end = groups.get(n + 1).map_or(slice.len(), |g| g.0);
                let first = k;
                while k < i && self.clusters[k].r.start - r.start < end {
                    k += 1;
                }
                if k == first {
                    continue;
                }
                let rtl = levels
                    .as_ref()
                    .and_then(|b| b.levels.get(start))
                    .is_some_and(|l| l.is_rtl());
                for (index, c) in self.clusters[first..k].iter().enumerate() {
                    let edge = |pos: usize| {
                        let along = (right - left) * (pos as f32 / (k - first) as f32);
                        x + if rtl { right - along } else { left + along }
                    };
                    stops.push((c.r.start, edge(index)));
                    stops.push((c.r.end, edge(index + 1)));
                }
            }
            if groups.is_empty() {
                stops.push((r.start, x));
                stops.push((r.end, x + shaped.width()));
            }
            let dx = shaped.width();
            fragments.push(Fragment { x, line: shaped });
            x += dx;
        }
        if stops.is_empty() {
            stops.push((start, px(0.)))
        }
        stops.dedup_by_key(|p| p.0);
        line.natural_text_width = x;
        self.lines.push(Laid {
            line,
            next,
            fragments,
            stops,
        });
        self.next = next;
        let line_index = self.active;
        self.active += 1;
        Some(line_index)
    }
    pub fn end_layout(&mut self) {
        self.lines.truncate(self.active)
    }
    pub fn line_count(&self) -> usize {
        self.active
    }
    pub fn line_at(&self, index: usize) -> Option<&Line> {
        self.lines.get(..self.active)?.get(index).map(|r| &r.line)
    }
    pub fn line_for_text_position(&self, offset: usize) -> Option<usize> {
        let rows = &self.lines[..self.active];
        (!rows.is_empty()).then(|| {
            rows.partition_point(|r| r.line.text_start <= offset)
                .saturating_sub(1)
        })
    }
    pub fn maximum_width(&self) -> Pixels {
        self.lines[..self.active]
            .iter()
            .map(|r| r.line.natural_text_width)
            .fold(px(0.), Pixels::max)
    }
    pub fn cursor_to_x(&self, line: usize, at: usize) -> Option<Pixels> {
        let l = self.lines[..self.active].get(line)?;
        let i = l
            .stops
            .partition_point(|&(p, _)| p < at)
            .min(l.stops.len() - 1);
        Some(
            l.line.position.x
                + if self.wrap != Wrap::None {
                    l.stops[i].1.min(l.line.width)
                } else {
                    l.stops[i].1
                },
        )
    }
    pub fn x_to_cursor(&self, line: usize, x: Pixels) -> Option<usize> {
        let l = self.lines[..self.active].get(line)?;
        let local = x - l.line.position.x;
        let mut best = l.stops[0];
        for &p in &l.stops {
            if (p.1 - local).abs() <= (best.1 - local).abs() {
                best = p
            }
        }
        Some(best.0)
    }
    pub fn draw(&self, origin: Point<Pixels>, w: &mut Window, cx: &mut App) {
        for l in &self.lines[..self.active] {
            for f in &l.fragments {
                let height = l.line.ascent + l.line.descent;
                let native_baseline =
                    f.line.ascent + (height - f.line.ascent - f.line.descent) / 2.;
                let p = origin + l.line.position + point(f.x, l.line.ascent - native_baseline);
                let _ = f.line.paint(p, height, TextAlign::Left, None, w, cx);
            }
        }
    }
}
