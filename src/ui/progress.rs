// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Lawn paint and headless geometry for the Base Progress primitive.
//! The native GPUI animation follows the app’s reduced-motion preference.
//! BusyIndicator uses the bundled refresh glyph and GPUI’s SVG rotation.
use super::{
    animation::{Animation as ToolkitAnimation, Easing},
    geometry::{RectF, SizeF},
};
use std::time::Duration;

#[cfg(feature = "gpui-fast")]
pub use gpui_base::{Progress, ProgressIndicator, ProgressTrack};
#[cfg(feature = "gpui-fast")]
pub use native::progress;

/// Headless Cutefish geometry. Values here are fractions; the Base element's
/// public `Progress::value` follows its canonical 0..=100 percentage API.
#[derive(Default)]
pub struct ProgressModel {
    value: f64,
    indeterminate: bool,
    preferred_width: Option<f64>,
}
impl ProgressModel {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_value(&mut self, value: f64) {
        self.value = if value.is_nan() {
            0.
        } else {
            value.clamp(0., 1.)
        };
    }
    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn set_indeterminate(&mut self, indeterminate: bool) {
        self.indeterminate = indeterminate;
    }
    pub fn is_indeterminate(&self) -> bool {
        self.indeterminate
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: 200.,
            height: 6.,
        }
    }
    pub fn set_preferred_width(&mut self, width: Option<f64>) {
        self.preferred_width = width;
    }
    fn fill_rect_at(value: f64, indeterminate: bool, phase: f64, size: SizeF) -> Option<RectF> {
        if indeterminate {
            let width = size.height.max(size.width / 3.);
            Some(RectF {
                x: (size.width - width) * phase,
                y: 0.,
                width,
                height: size.height,
            })
        } else if value > 0. {
            Some(RectF {
                x: 0.,
                y: 0.,
                width: size.height.max(size.width * value),
                height: size.height,
            })
        } else {
            None
        }
    }
    /// Logical rectangle drawn in the accent color, for an already-eased phase.
    pub fn fill_rect(&self, size: SizeF, phase: f64) -> Option<RectF> {
        Self::fill_rect_at(self.value, self.indeterminate, phase, size)
    }
}

/// The refresh glyph turning once per duration, as in Cutefish BusyIndicator.
pub struct BusyIndicator {
    running: bool,
    visible: bool,
    angle: f64,
    duration: Duration,
    color: Option<super::geometry::Color>,
    animation: Option<ToolkitAnimation>,
}
impl Default for BusyIndicator {
    fn default() -> Self {
        Self {
            running: true,
            visible: true,
            angle: 0.,
            duration: Duration::from_millis(1000),
            color: None,
            animation: None,
        }
    }
}
impl BusyIndicator {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
        if let Some(animation) = &mut self.animation {
            if running && self.visible {
                animation.start();
            } else {
                animation.stop();
            }
        }
    }
    pub fn is_running(&self) -> bool {
        self.running
    }
    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = duration;
        if let Some(animation) = &mut self.animation {
            animation.duration = duration;
        }
    }
    pub fn set_color(&mut self, color: Option<super::geometry::Color>) {
        self.color = color;
    }
    pub fn color(&self) -> Option<super::geometry::Color> {
        self.color
    }
    pub fn angle(&self) -> f64 {
        self.angle
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: 22.,
            height: 22.,
        }
    }
    // Explicit visibility for owners which retain this entity while hidden.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        if !visible && let Some(animation) = &mut self.animation {
            animation.stop();
        }
    }
    fn animation(&mut self) -> Option<&mut ToolkitAnimation> {
        if !self.running || !self.visible {
            return None;
        }
        let animation = self.animation.get_or_insert_with(|| {
            let mut a = ToolkitAnimation::new();
            a.duration = self.duration;
            a.easing = Easing::Linear;
            a.loops = ToolkitAnimation::INFINITE;
            a
        });
        if !animation.is_running() {
            animation.start();
        }
        Some(animation)
    }
    /// Frame time in nanoseconds from a monotonic clock, for deterministic
    /// source-behavior tests and non-GPUI hosts.
    pub fn tick(&mut self, time_ns: u64) -> Option<f64> {
        if let Some(value) = self.animation()?.tick(time_ns) {
            self.angle = value * 360.;
        }
        Some(self.angle)
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::theme::Theme;
    use gpui::{
        Animation, AnimationExt, App, Bounds, Context, Rgba, Window, bounce, canvas, fill, point,
        prelude::*, px, size,
    };

    #[derive(gpui::IntoElement)]
    struct Track {
        width: f64,
        height: f64,
        value: f64,
        indeterminate: bool,
        phase: f32,
        track: Rgba,
        highlight: Rgba,
    }
    impl RenderOnce for Track {
        fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
            canvas(
                |_, _, _| (),
                move |b, (), window, _| {
                    let sz = SizeF {
                        width: b.size.width.into(),
                        height: b.size.height.into(),
                    };
                    let radius = px((sz.width.min(sz.height) / 2.) as f32);
                    window.paint_quad(fill(b, self.track).corner_radii(radius));
                    if let Some(r) = ProgressModel::fill_rect_at(
                        self.value,
                        self.indeterminate,
                        self.phase.into(),
                        sz,
                    ) {
                        let b = Bounds::new(
                            b.origin + point(r.x.into(), r.y.into()),
                            size(r.width.into(), r.height.into()),
                        );
                        window.paint_quad(fill(b, self.highlight).corner_radii(radius));
                    }
                },
            )
            .w(px(self.width as f32))
            .max_w_full()
            .h(px(self.height as f32))
        }
    }
    // Cutefish Animation::Easing::InOutCubic (GPUI's ease_in_out is quadratic).
    fn in_out_cubic(t: f32) -> f32 {
        if t < 0.5 {
            4. * t * t * t
        } else {
            1. - (-2. * t + 2.).powi(3) / 2.
        }
    }
    /// Construct the styled Base element directly. The ID belongs to the caller.
    pub fn progress(id: impl Into<gpui::ElementId>, model: &ProgressModel, cx: &App) -> Progress {
        let hint = model.size_hint();
        let theme = Theme::current(cx);
        let track = Track {
            width: model.preferred_width.unwrap_or(hint.width),
            height: hint.height,
            value: model.value,
            indeterminate: model.indeterminate,
            phase: 0.,
            track: theme.alternate_background.into(),
            highlight: theme.highlight.into(),
        };
        let track = if model.indeterminate {
            track
                .with_animation(
                    "progress",
                    Animation::new(Duration::from_secs(2))
                        .repeat()
                        .with_easing(bounce(in_out_cubic)),
                    |mut track, phase| {
                        track.phase = phase;
                        track
                    },
                )
                .into_any_element()
        } else {
            track.into_any_element()
        };
        // The Base control owns only passive accessibility semantics.
        // Lawn retains the normalized f64 model, canvas and animation.
        // Use the same constraints on the root as the original canvas;
        // the child is still responsible for the existing paint.
        Progress::new(id)
            .value((model.value * 100.) as f32)
            .indeterminate(model.indeterminate)
            .w(px(model.preferred_width.unwrap_or(hint.width) as f32))
            .max_w_full()
            .h(px(hint.height as f32))
            .child(track)
    }
    impl Render for ProgressModel {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            progress(("lawn-progress", cx.entity_id()), self, cx)
        }
    }
    impl Render for BusyIndicator {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            use gpui::{Transformation, div, radians, svg};
            let hint = self.size_hint();
            let root = div().w(px(hint.width as f32)).h(px(hint.height as f32));
            if !self.running || !self.visible {
                return root.into_any_element();
            }
            if !cx.reduce_motion() {
                if let Some(value) = self.animation().and_then(|a| a.frame(window, cx)) {
                    self.angle = value * 360.;
                }
            }
            let color: Rgba = self.color.unwrap_or(Theme::current(cx).text).into();
            let glyph = super::super::icon::with_glyph_data("refresh", hint.width, |bytes| {
                svg()
                    .size_full()
                    .data(bytes)
                    .text_color(color)
                    .with_transformation(Transformation::rotate(radians(
                        self.angle.to_radians() as f32
                    )))
            });
            if let Some(glyph) = glyph {
                root.child(glyph).into_any_element()
            } else {
                root.into_any_element()
            }
        }
    }
}
