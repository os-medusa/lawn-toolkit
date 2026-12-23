// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! ProgressBar from Cutefish Toolkit's ui/progress_bar.{h,cpp}.
//! The native GPUI animation follows the app’s reduced-motion preference.
//! BusyIndicator, the separate icon-based widget in that file, is not part of this port.
use super::geometry::{RectF, SizeF};

#[derive(Default)]
pub struct ProgressBar {
    value: f64,
    indeterminate: bool,
    preferred_width: Option<f64>,
}
impl ProgressBar {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(0., 1.);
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

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::theme::Theme;
    use gpui::{
        Animation, AnimationExt, App, Bounds, Context, Rgba, Window, bounce, canvas, fill, point,
        prelude::*, px, size,
    };
    use std::time::Duration;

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
                    if let Some(r) = ProgressBar::fill_rect_at(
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
    impl Render for ProgressBar {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let hint = self.size_hint();
            let theme = Theme::current(cx);
            let track = Track {
                width: self.preferred_width.unwrap_or(hint.width),
                height: hint.height,
                value: self.value,
                indeterminate: self.indeterminate,
                phase: 0.,
                track: theme.alternate_background.into(),
                highlight: theme.highlight.into(),
            };
            if self.indeterminate {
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
            }
        }
    }
}
