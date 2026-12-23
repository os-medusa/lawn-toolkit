// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of the public Label text properties. Shaping and elision are provided
//! by GPUI, not by a second implementation of the upstream Skia paragraph.
//!
//! Native runs preserve color, weight, italics, underline and OpenType features.
//! Alignment, elision, wrapping and fixed line height use GPUI layout. Exact
//! Skia advance rounding, wrap-anywhere, letter spacing, subpixel-AA overrides,
//! baseline/ink queries and point-to-link hit testing are not yet ported. The
//! byte-oriented link lookup is for consumers that already have a text index.
//! Do not assume pixel-identical glyph positions between the two backends.
use super::{color_mixer::ColorRecipe, theme::Theme};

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
        self.text = text.into();
        self.spans.clear();
    }
    pub fn set_spans(&mut self, spans: Vec<Span>) {
        self.text = spans.iter().map(|s| s.text.as_str()).collect();
        self.spans = spans;
    }
    pub fn set_font_size(&mut self, size: f64) {
        self.font_size = size;
    }
    pub fn set_font_family(&mut self, family: impl Into<String>) {
        self.font_family = family.into();
    }
    pub fn set_weight(&mut self, weight: i32) {
        self.weight = Some(weight);
    }
    pub fn set_font_features(&mut self, features: Vec<(String, u32)>) {
        self.features = features;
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
        self.wrap = wrap;
    }
    pub fn set_fixed_line_height(&mut self, height: f64) {
        self.fixed_line_height = height;
    }
    pub fn set_elide(&mut self, elide: Elide) {
        self.elide = elide;
    }
    pub fn set_maximum_line_count(&mut self, count: usize) {
        self.maximum_line_count = count;
    }
    pub fn set_text_alignment(&mut self, alignment: TextAlignment) {
        self.alignment = alignment;
    }
    pub fn set_vertically_centered(&mut self, centered: bool) {
        self.vertically_centered = centered;
    }
    pub fn set_baseline(&mut self, y: f64) {
        self.baseline = (y >= 0.0).then_some(y);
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
        App, Context, Div, Font, FontFeatures, FontStyle, FontWeight, Render, Rgba, SharedString,
        StyledText, TextAlign, TextRun, UnderlineStyle, Window, div, prelude::*, px,
    };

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
            let ascent = text.ascent(id, size);
            let line_height = if self.fixed_line_height > 0.0 {
                px(self.fixed_line_height as f32)
            } else {
                (ascent + text.descent(id, size)).ceil()
            };
            let pad = self.baseline.map_or(0.0, |y| {
                let scale = window.scale_factor();
                (((y as f32 - f32::from(ascent)) * scale).round() / scale).max(0.)
            });
            (line_height, px(pad))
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
            let mut el = div()
                .min_w_0()
                .flex()
                .flex_col()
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
            el.child(styled)
        }
    }

    impl Render for Label {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.element(window, cx)
        }
    }
}
