// SPDX-License-Identifier: BSD-3-Clause
//! Passive time-series plot built on gpui-base's numeric scale and line shape.
//! Sampling, cadence, range and accessible summary belong to the caller.
use super::{geometry::Color, theme::Theme};
use gpui::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Rgba, StatefulInteractiveElement, Styled, Window, canvas, div, px,
};
use gpui_base::plot::{
    Curve,
    scale::{Scale, ScaleLinear},
    shape::Line,
};

/// Bound render work for a small inline chart. Downsample larger histories at
/// the data source, preserving extrema and missing observations.
pub const MAX_SAMPLES: usize = 512;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SparklineError {
    InvalidRange,
    InvalidSample,
    TooManySamples,
    EmptySummary,
}

/// A non-interactive chart with an explicit, fixed domain and equal time
/// intervals. `None` marks missing data, not zero; no stroke crosses a gap.
/// Provide a localized accessible summary containing the relevant values and
/// units. This element does not sample, animate, or request periodic frames.
#[derive(IntoElement)]
pub struct Sparkline {
    id: ElementId,
    summary: String,
    samples: Vec<Option<f64>>,
    range: [f64; 2],
    color: Option<Color>,
}

impl Sparkline {
    pub fn new(
        id: impl Into<ElementId>,
        summary: impl Into<String>,
        samples: Vec<Option<f64>>,
        range: [f64; 2],
    ) -> Result<Self, SparklineError> {
        let summary = summary.into();
        if summary.trim().is_empty() {
            return Err(SparklineError::EmptySummary);
        }
        if !range.iter().all(|v| v.is_finite())
            || range[0] >= range[1]
            || !(range[1] - range[0]).is_finite()
        {
            return Err(SparklineError::InvalidRange);
        }
        if samples.len() > MAX_SAMPLES {
            return Err(SparklineError::TooManySamples);
        }
        if samples
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || *v < range[0] || *v > range[1])
        {
            return Err(SparklineError::InvalidSample);
        }
        Ok(Self {
            id: id.into(),
            summary,
            samples,
            range,
            color: None,
        })
    }

    /// Override the default Lawn theme accent, for example for a second
    /// series shown in another separately named chart.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

fn paint_series(
    bounds: Bounds<Pixels>,
    samples: &[Option<f64>],
    range: [f64; 2],
    color: Color,
    window: &mut Window,
) {
    let width = bounds.size.width.as_f32();
    let height = bounds.size.height.as_f32();
    if samples.is_empty() || width <= 6. || height <= 6. {
        return;
    }
    let x = ScaleLinear::new([0., (samples.len() - 1) as f64], [3., width - 3.]);
    let y = ScaleLinear::new(range, [height - 3., 3.]);
    let rgba = Rgba::from(color);
    // Feed each contiguous run to Base Line. Its ordinary projection drops
    // undefined points and would otherwise connect across a telemetry gap.
    let mut index = 0;
    while index < samples.len() {
        let start = index;
        while index < samples.len() && samples[index].is_some() {
            index += 1;
        }
        if index > start {
            let n = index - start;
            let xs = x.clone();
            let ys = y.clone();
            let total = samples.len();
            let line = Line::new()
                .data((start..index).map(|i| (i as f64, samples[i].unwrap())))
                .x(move |(i, _)| {
                    if total == 1 {
                        Some(width * 0.5)
                    } else {
                        xs.tick(i)
                    }
                })
                .y(move |(_, value)| ys.tick(value))
                .curve(Curve::Linear)
                .stroke(rgba)
                .stroke_width(px(1.5));
            if n == 1 {
                // An isolated sample still represents data. Draw one dot,
                // not a fabricated line to either neighboring observation.
                line.dot()
                    .dot_size(px(4.))
                    .dot_fill(rgba)
                    .paint(&bounds, window);
            } else {
                line.paint(&bounds, window);
            }
        }
        index += 1;
    }
}

impl RenderOnce for Sparkline {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(Theme::current(cx).highlight);
        let samples = self.samples;
        let range = self.range;
        div()
            .id(self.id)
            .role(gpui::Role::Image)
            .aria_label(self.summary)
            .w_full()
            .h(px(44.))
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        paint_series(bounds, &samples, range, color, window);
                    },
                )
                .size_full(),
            )
    }
}
