// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of the public Label text properties. Shaping and elision are provided
//! by GPUI, not by a second implementation of the upstream Skia paragraph.
//!
//! Native runs preserve color, weight, italics, underline and OpenType features.
//! Alignment, elision, wrapping and fixed line height use GPUI layout. Exact
//! Skia advance rounding, wrap-anywhere, letter spacing, subpixel-AA overrides,
//! and exact shaped-glyph raster ink bounds are unavailable. Line geometry,
//! displayed text and coordinate link queries use the actual native layout
//! from the last prepaint, not a separately measured paragraph. GPUI's row
//! ascent/line-height placement and glyph advances can differ from Skia.
use super::{color_mixer::ColorRecipe, geometry::PointF, theme::Theme};

/// A painted row, in logical pixels relative to the label. Width is the
/// natural advance before alignment; baseline is before device snapping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineGeometry {
    pub width: f64,
    pub top: f64,
    pub baseline: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TextAlignment {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Elide {
    None,
    #[default]
    Right,
    Middle,
}

#[derive(Clone, Default)]
pub struct Span {
    pub text: String,
    pub weight: i32,
    pub color: Option<ColorRecipe>,
    pub italic: bool,
    pub underline: bool,
    pub link: String,
}

#[derive(Clone, Default)]
pub struct Label {
    text: String,
    spans: Vec<Span>,
    font_size: f64,
    font_family: String,
    // None = the default label weight (400).
    weight: Option<i32>,
    features: Vec<(String, u32)>,
    color: Option<ColorRecipe>,
    disable_fade: bool,
    disabled: bool,
    wrap: bool,
    fixed_line_height: f64,
    maximum_line_count: usize,
    elide: Elide,
    alignment: TextAlignment,
    vertically_centered: bool,
    baseline: Option<f64>,
    #[cfg(feature = "gpui-fast")]
    layout: native::LayoutCache,
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.text == text && self.spans.is_empty() {
            return;
        }
        self.text = text;
        self.spans.clear();
        self.invalidate_layout();
    }
    pub fn set_spans(&mut self, spans: Vec<Span>) {
        self.text = spans.iter().map(|s| s.text.as_str()).collect();
        self.spans = spans;
        self.invalidate_layout();
    }
    pub fn set_font_size(&mut self, size: f64) {
        if self.font_size != size {
            self.font_size = size;
            self.invalidate_layout();
        }
    }
    pub fn set_font_family(&mut self, family: impl Into<String>) {
        let family = family.into();
        if self.font_family != family {
            self.font_family = family;
            self.invalidate_layout();
        }
    }
    pub fn set_weight(&mut self, weight: i32) {
        if self.weight != Some(weight) {
            self.weight = Some(weight);
            self.invalidate_layout();
        }
    }
    pub fn set_font_features(&mut self, features: Vec<(String, u32)>) {
        if self.features != features {
            self.features = features;
            self.invalidate_layout();
        }
    }
    pub fn set_color(&mut self, color: Option<ColorRecipe>) {
        self.color = color;
    }
    pub fn set_fades_when_disabled(&mut self, fades: bool) {
        self.disable_fade = !fades;
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.disabled = !enabled;
    }
    pub fn set_wrap(&mut self, wrap: bool) {
        if self.wrap != wrap {
            self.wrap = wrap;
            self.invalidate_layout();
        }
    }
    pub fn set_fixed_line_height(&mut self, height: f64) {
        if self.fixed_line_height != height {
            self.fixed_line_height = height;
            self.invalidate_layout();
        }
    }
    pub fn set_elide(&mut self, elide: Elide) {
        if self.elide != elide {
            self.elide = elide;
            self.invalidate_layout();
        }
    }
    pub fn set_maximum_line_count(&mut self, count: usize) {
        if self.maximum_line_count != count {
            self.maximum_line_count = count;
            self.invalidate_layout();
        }
    }
    pub fn set_text_alignment(&mut self, alignment: TextAlignment) {
        if self.alignment != alignment {
            self.alignment = alignment;
            self.invalidate_layout();
        }
    }
    pub fn set_vertically_centered(&mut self, centered: bool) {
        if self.vertically_centered != centered {
            self.vertically_centered = centered;
            self.invalidate_layout();
        }
    }
    pub fn set_baseline(&mut self, y: f64) {
        let baseline = (y >= 0.0).then_some(y);
        if self.baseline != baseline {
            self.baseline = baseline;
            self.invalidate_layout();
        }
    }

    fn invalidate_layout(&mut self) {
        #[cfg(feature = "gpui-fast")]
        {
            self.layout = Default::default();
        }
    }

    /// How many visual rows were laid out in the last native prepaint.
    /// Before layout (or without the GPUI backend), zero.
    pub fn line_count(&self) -> usize {
        #[cfg(feature = "gpui-fast")]
        if let Some(layout) = self.layout.0.borrow().as_ref() {
            return layout.rows.len();
        }
        0
    }

    pub fn line_geometry(&self, line: usize) -> Option<LineGeometry> {
        #[cfg(feature = "gpui-fast")]
        if let Some(layout) = self.layout.0.borrow().as_ref() {
            return layout.rows.get(line).map(|row| row.geometry);
        }
        let _ = line;
        None
    }

    /// The actual displayed text, including native ellipsis, without
    /// additional hard newlines at the soft wraps.
    pub fn shown_text(&self) -> String {
        #[cfg(feature = "gpui-fast")]
        if let Some(layout) = self.layout.0.borrow().as_ref() {
            return layout.shown.clone();
        }
        self.text.clone()
    }

    pub fn is_elided(&self) -> bool {
        #[cfg(feature = "gpui-fast")]
        if let Some(layout) = self.layout.0.borrow().as_ref() {
            return layout.elided;
        }
        false
    }

    /// The first row's baseline, before device snapping, after native layout.
    pub fn baseline_offset(&self) -> Option<f64> {
        self.line_geometry(0).map(|row| row.baseline)
    }

    /// Text.linkAt: a point in the label's coordinates, excluding space
    /// outside a painted row and characters removed by elision.
    pub fn link_at(&self, point: PointF) -> Option<&str> {
        #[cfg(feature = "gpui-fast")]
        {
            let layout = self.layout.0.borrow();
            let index = layout.as_ref()?.index_for_position(point)?;
            return self.link_at_byte(index);
        }
        #[cfg(not(feature = "gpui-fast"))]
        {
            let _ = point;
            None
        }
    }

    /// Same double rounding as TextContext::pixelSize.
    pub fn pixel_size(&self, theme: &Theme) -> f64 {
        let size = if self.font_size > 0.0 {
            self.font_size
        } else {
            theme.font_size()
        };
        (((size * 100.0 + 0.5).floor()) / 100.0).round()
    }
    pub fn opacity(&self) -> f32 {
        if self.disabled && !self.disable_fade {
            0.6
        } else {
            1.0
        }
    }

    /// Resolve the byte-oriented links stored by the source span API. This
    /// accepts a UTF-8 offset, not a coordinate in the rendered label.
    pub fn link_at_byte(&self, byte: usize) -> Option<&str> {
        let mut end = 0;
        self.spans.iter().find_map(|s| {
            let start = end;
            end += s.text.len();
            (byte >= start && byte < end && !s.link.is_empty()).then_some(s.link.as_str())
        })
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        color_provider::ColorProvider,
        geometry::{Color, SizeF},
    };
    use gpui::{
        App, Context, Div, Font, FontFeatures, FontStyle, FontWeight, Pixels, Render, Rgba,
        SharedString, StyledText, TextAlign, TextLayout, TextRun, UnderlineStyle, Window,
        WrappedLineLayout, canvas, div, point, prelude::*, px,
    };
    use std::{cell::RefCell, rc::Rc, sync::Arc};

    #[derive(Default)]
    pub(super) struct LayoutCache(pub Rc<RefCell<Option<LayoutSnapshot>>>);
    impl Clone for LayoutCache {
        fn clone(&self) -> Self {
            // A new Label has not had its own geometry laid out yet.
            Self::default()
        }
    }

    pub(super) struct LayoutSnapshot {
        pub shown: String,
        pub elided: bool,
        pub rows: Vec<VisualRow>,
        link_prefix: usize,
    }

    pub(super) struct VisualRow {
        pub geometry: LineGeometry,
        left: f64,
        native: Arc<WrappedLineLayout>,
        paragraph_start: usize,
        row: usize,
    }

    impl LayoutSnapshot {
        fn capture(
            layout: &TextLayout,
            label_origin: gpui::Point<Pixels>,
            alignment: TextAlignment,
            content: &str,
            wrap: bool,
            elide: Elide,
            has_links: bool,
        ) -> Self {
            let shown = layout.text();
            let text_bounds = layout.bounds();
            let h = layout.line_height();
            let elided = shown != content;
            // Upstream never gives links to a replacement wrapped/elided
            // paragraph. Plain end-elision keeps the original visible prefix,
            // but the synthetic ellipsis is not itself a link.
            let link_prefix = if !has_links {
                0
            } else if !elided {
                content.len()
            } else if !wrap && elide == Elide::Right {
                shown
                    .strip_suffix('…')
                    .filter(|prefix| content.starts_with(prefix))
                    .map_or(0, str::len)
            } else {
                0
            };
            let mut rows = Vec::new();
            let mut top = text_bounds.origin.y - label_origin.y;
            let mut paragraph_start = 0;
            if !content.is_empty() {
                for native in layout.line_layouts() {
                    let source = &native.unwrapped_layout;
                    let baseline_in_row = (h - source.ascent - source.descent) / 2. + source.ascent;
                    let mut start_x = Pixels::ZERO;
                    for (row, end_x) in native
                        .wrap_boundaries
                        .iter()
                        .map(|at| source.runs[at.run_ix].glyphs[at.glyph_ix].position.x)
                        .chain(std::iter::once(source.width))
                        .enumerate()
                    {
                        let width = end_x - start_x;
                        // GPUI's own paint_line aligns each visual row
                        // independently, by its shaped advance.
                        let left = match alignment {
                            TextAlignment::Left => text_bounds.origin.x,
                            TextAlignment::Center => {
                                (text_bounds.origin.x * 2. + text_bounds.size.width - width) / 2.
                            }
                            TextAlignment::Right => {
                                text_bounds.origin.x + text_bounds.size.width - width
                            }
                        } - label_origin.x;
                        rows.push(VisualRow {
                            geometry: LineGeometry {
                                width: width.into(),
                                top: top.into(),
                                baseline: (top + baseline_in_row).into(),
                                height: h.into(),
                            },
                            left: left.into(),
                            native: native.clone(),
                            paragraph_start,
                            row,
                        });
                        top += h;
                        start_x = end_x;
                    }
                    // Native shape_text splits hard-newline paragraphs.
                    paragraph_start += native.len() + 1;
                }
            }
            Self {
                shown,
                elided,
                rows,
                link_prefix,
            }
        }

        pub fn index_for_position(&self, p: PointF) -> Option<usize> {
            if self.link_prefix == 0 {
                return None;
            }
            let row = self.rows.iter().find(|row| {
                p.y >= row.geometry.top && p.y < row.geometry.top + row.geometry.height
            })?;
            if !(p.x >= row.left && p.x < row.left + row.geometry.width) {
                return None;
            }
            // TextLayout::index_for_position uses the unaligned row origin;
            // use the native wrapped line's own hit test after undoing the
            // actual alignment. A centre y avoids a roundoff at row bounds.
            let h = px(row.geometry.height as f32);
            let byte = row
                .native
                .index_for_position(
                    point(px((p.x - row.left) as f32), h * (row.row as f32 + 0.5)),
                    h,
                )
                .ok()?
                + row.paragraph_start;
            (byte < self.link_prefix).then_some(byte)
        }
    }

    impl Label {
        fn font(&self, theme: &Theme) -> Font {
            let mut f = Font::default();
            let family = if self.font_family.is_empty() {
                &theme.font_family
            } else {
                &self.font_family
            };
            if !family.is_empty() {
                f.family = family.clone().into();
            }
            f.weight = FontWeight(self.weight.unwrap_or(400) as f32);
            f.features = FontFeatures::new(
                self.features
                    .iter()
                    .filter_map(|(tag, value)| tag.parse().ok().map(|tag| (tag, *value))),
            );
            f
        }

        // Native shaped glyphs and decorations use the span's bytes, never its
        // character count. Use explicit TextRuns to preserve alpha exactly.
        fn runs(
            &self,
            base: &Font,
            provider: &ColorProvider,
            override_color: Option<Color>,
            len: usize,
        ) -> Vec<TextRun> {
            let color = override_color.unwrap_or_else(|| {
                self.color
                    .as_ref()
                    .map_or(provider.theme().text, |r| r.resolve(provider))
            });
            let default_run = TextRun {
                len,
                font: base.clone(),
                color: Rgba::from(color).into(),
                ..Default::default()
            };
            if self.spans.is_empty() {
                return vec![default_run];
            }
            let mut remaining = len;
            self.spans
                .iter()
                .filter_map(|s| {
                    let run_len = remaining.min(s.text.len());
                    if run_len == 0 {
                        return None;
                    }
                    remaining -= run_len;
                    let mut run = default_run.clone();
                    run.len = run_len;
                    if s.weight > 0 {
                        run.font.weight = FontWeight(s.weight as f32);
                    }
                    if s.italic {
                        run.font.style = FontStyle::Italic;
                    }
                    if override_color.is_none() {
                        if let Some(c) = &s.color {
                            run.color = Rgba::from(c.resolve(provider)).into();
                        }
                    }
                    if s.underline || !s.link.is_empty() {
                        run.underline = Some(UnderlineStyle {
                            thickness: px(1.),
                            ..Default::default()
                        });
                    }
                    Some(run)
                })
                .collect()
        }

        fn content(&self) -> &str {
            if self.wrap {
                &self.text
            } else {
                self.text.split('\n').next().unwrap_or("")
            }
        }
        fn metrics(
            &self,
            window: &Window,
            theme: &Theme,
            font: &Font,
        ) -> (gpui::Pixels, gpui::Pixels) {
            let text = window.text_system();
            let size = px(self.pixel_size(theme) as f32);
            let id = text.resolve_font(font);
            // The upstream metrics are distances, including a positive descent.
            // The native backend may expose its signed font-axis descent.
            let ascent = text.ascent(id, size).abs();
            let line_height = if self.fixed_line_height > 0.0 {
                px(self.fixed_line_height as f32)
            } else {
                (ascent + text.descent(id, size).abs()).ceil()
            };
            let pad = self.baseline.map_or(0.0, |y| {
                let scale = window.scale_factor();
                (((y as f32 - f32::from(ascent)) * scale).round() / scale).max(0.)
            });
            (line_height, px(pad))
        }
        /// Unrounded native metrics of the requested font. As with the
        /// line's measured ascent these use GPUI font resolution, never an
        /// estimated glyph rectangle.
        pub fn ascent(&self, window: &Window, cx: &App) -> f64 {
            let theme = ColorProvider::current(cx).theme();
            let text = window.text_system();
            let id = text.resolve_font(&self.font(theme));
            text.ascent(id, px(self.pixel_size(theme) as f32))
                .abs()
                .into()
        }
        pub fn descent(&self, window: &Window, cx: &App) -> f64 {
            let theme = ColorProvider::current(cx).theme();
            let text = window.text_system();
            let id = text.resolve_font(&self.font(theme));
            text.descent(id, px(self.pixel_size(theme) as f32))
                .abs()
                .into()
        }
        pub fn x_height(&self, window: &Window, cx: &App) -> f64 {
            let theme = ColorProvider::current(cx).theme();
            let text = window.text_system();
            let id = text.resolve_font(&self.font(theme));
            text.x_height(id, px(self.pixel_size(theme) as f32)).into()
        }

        /// Measure the natural text using the same native shaper as rendering.
        pub fn size_hint(&self, window: &Window, cx: &App) -> SizeF {
            self.measure(None, window, cx)
        }
        /// Height of the same paragraph when laid out at the supplied width.
        pub fn height_for_width(&self, width: f64, window: &Window, cx: &App) -> f64 {
            self.measure(self.wrap.then_some(px(width.max(1.) as f32)), window, cx)
                .height
        }
        fn measure(&self, width: Option<gpui::Pixels>, window: &Window, cx: &App) -> SizeF {
            let provider = ColorProvider::current(cx);
            let theme = provider.theme();
            let font = self.font(theme);
            let (line_height, pad) = self.metrics(window, theme, &font);
            let text = self.content();
            let runs = self.runs(&font, provider, None, text.len());
            let shaped = window.text_system().shape_text(
                SharedString::from(text.to_owned()),
                px(self.pixel_size(theme) as f32),
                &runs,
                width,
                (self.wrap && self.maximum_line_count > 0).then_some(self.maximum_line_count),
            );
            let mut size = SizeF {
                width: 0.0,
                height: f64::from(f32::from(pad)),
            };
            if let Ok(lines) = shaped {
                for line in &lines {
                    size.width = size.width.max(f64::from(f32::from(line.width())));
                    size.height += f64::from(f32::from(line.size(line_height).height));
                }
                if !lines.is_empty() {
                    return size;
                }
            }
            size.height += f64::from(f32::from(line_height));
            size
        }

        pub fn element(&self, window: &Window, cx: &App) -> Div {
            self.element_with_color(None, window, cx)
        }

        pub(in crate::ui) fn element_with_color(
            &self,
            override_color: Option<Color>,
            window: &Window,
            cx: &App,
        ) -> Div {
            let provider = ColorProvider::current(cx);
            let theme = provider.theme();
            let font = self.font(theme);
            let (height, pad) = self.metrics(window, theme, &font);
            let text = self.content();
            let runs = self.runs(&font, provider, override_color, text.len());
            let styled = StyledText::new(text.to_owned()).with_runs(runs);
            let layout = styled.layout().clone();
            let mut el = div()
                .min_w_0()
                .flex()
                .flex_col()
                // The native ellipsis measurement must use the same base
                // font as the text's explicit runs.
                .font(font)
                .text_size(px(self.pixel_size(theme) as f32))
                .line_height(height)
                .pt(pad)
                .opacity(self.opacity())
                .text_align(match self.alignment {
                    TextAlignment::Left => TextAlign::Left,
                    TextAlignment::Right => TextAlign::Right,
                    TextAlignment::Center => TextAlign::Center,
                });
            if self.vertically_centered && self.baseline.is_none() {
                el = el.justify_center();
            }
            if self.wrap {
                el = el.whitespace_normal();
                if self.maximum_line_count > 0 {
                    el = el.line_clamp(self.maximum_line_count).text_ellipsis();
                }
            } else {
                el = el.whitespace_nowrap();
                el = match self.elide {
                    Elide::Right => el.overflow_hidden().text_ellipsis(),
                    Elide::Middle if self.spans.is_empty() => {
                        el.overflow_hidden().text_ellipsis_middle()
                    }
                    _ => el,
                };
            }
            let el = el.child(styled);
            if override_color.is_some() {
                // StyledLabel's offset shadow is not the label's foreground
                // geometry.
                return el;
            }
            let cache = self.layout.0.clone();
            let content = text.to_owned();
            let alignment = self.alignment;
            let wrap = self.wrap;
            let elide = self.elide;
            let has_links = self.spans.iter().any(|span| !span.link.is_empty());
            // A zero-sized absolute native child follows the StyledText in
            // prepaint order. It reports the real parent origin (including
            // baseline padding/vertical centring differences) without
            // changing flex measurements or drawing any pixels.
            el.child(
                canvas(
                    move |bounds, _, _| {
                        // Many controls build a temporary Label just to
                        // create an element. With no surviving owner there
                        // are no geometry queries to answer.
                        if Rc::strong_count(&cache) == 1 {
                            return;
                        }
                        *cache.borrow_mut() = Some(LayoutSnapshot::capture(
                            &layout,
                            bounds.origin,
                            alignment,
                            &content,
                            wrap,
                            elide,
                            has_links,
                        ));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .left_0()
                .top_0()
                .w(px(0.))
                .h(px(0.)),
            )
        }
    }

    impl Render for Label {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.element(window, cx)
        }
    }
}
