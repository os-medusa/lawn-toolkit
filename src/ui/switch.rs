// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of ui/switch.{h,cpp}, using the frame timing and easing of ui/animation.cpp.
use super::{
    geometry::{Color, RectF, SizeF},
    toggle_control::{Kind, ToggleControl, ToggleEvents},
};
#[cfg(any(test, feature = "gpui-fast"))]
use std::time::Instant;
use std::{cell::Cell, ops::Deref};
const INDICATOR: SizeF = SizeF {
    width: 38.,
    height: 20.,
};
const HANDLE: f64 = 16.;
const HANDLE_MARGIN: f64 = 2.;

#[cfg(any(test, feature = "gpui-fast"))]
#[derive(Clone, Copy)]
struct Transition {
    start: Option<Instant>,
    handle_from: f64,
    color_from: f64,
}

pub struct Switch {
    control: ToggleControl,
    handle: Cell<f64>,
    color: Cell<f64>,
    #[cfg(any(test, feature = "gpui-fast"))]
    animation: Cell<Option<Transition>>,
    #[cfg(any(test, feature = "gpui-fast"))]
    mounted: Cell<bool>,
}
impl Switch {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            control: ToggleControl::new(text.into(), INDICATOR, 8., Kind::Switch),
            handle: Cell::new(0.),
            color: Cell::new(0.),
            #[cfg(any(test, feature = "gpui-fast"))]
            animation: Cell::new(None),
            #[cfg(any(test, feature = "gpui-fast"))]
            mounted: Cell::new(false),
        }
    }
    /// Programmatic changes snap, without a toggled callback or transition.
    pub fn set_checked(&self, checked: bool) {
        if self.checked.replace(checked) != checked {
            self.checked_changed(false);
        }
    }
    fn target(&self) -> f64 {
        if self.is_checked() { 1. } else { 0. }
    }
    fn checked_changed(&self, animated: bool) {
        #[cfg(any(test, feature = "gpui-fast"))]
        if animated && self.mounted.get() {
            self.animation.set(Some(Transition {
                start: None,
                handle_from: self.handle.get(),
                color_from: self.color.get(),
            }));
            return;
        }
        #[cfg(not(any(test, feature = "gpui-fast")))]
        let _ = animated;
        self.handle.set(self.target());
        self.color.set(self.target());
        #[cfg(any(test, feature = "gpui-fast"))]
        self.animation.set(None);
    }
    /// First frame anchors the transition; reversing starts at the values last drawn.
    #[cfg(any(test, feature = "gpui-fast"))]
    fn tick(&self, now: Instant) -> bool {
        let Some(mut transition) = self.animation.get() else {
            return false;
        };
        let start = *transition.start.get_or_insert(now);
        let ms = now.saturating_duration_since(start).as_secs_f64() * 1000.;
        let h = (ms / 250.).min(1.);
        let c = (ms / 125.).min(1.);
        let handle_t = (h * std::f64::consts::FRAC_PI_2).sin();
        let color_t = if c < 0.5 {
            4. * c * c * c
        } else {
            1. - (-2. * c + 2.).powi(3) / 2.
        };
        let to = self.target();
        self.handle
            .set(transition.handle_from + (to - transition.handle_from) * handle_t);
        self.color
            .set(transition.color_from + (to - transition.color_from) * color_t);
        self.animation
            .set(if h < 1. { Some(transition) } else { None });
        h < 1.
    }
    pub fn handle_rect(&self, rect: RectF) -> RectF {
        RectF {
            x: rect.x
                + HANDLE_MARGIN
                + (rect.width - HANDLE - 2. * HANDLE_MARGIN) * self.handle.get(),
            y: rect.y + (rect.height - HANDLE) / 2.,
            width: HANDLE,
            height: HANDLE,
        }
    }
    pub fn track_color(&self, from: Color, to: Color) -> Color {
        let mix = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * self.color.get() + 0.5) as u8;
        Color {
            r: mix(from.r, to.r),
            g: mix(from.g, to.g),
            b: mix(from.b, to.b),
            a: mix(from.a, to.a),
        }
    }
}
impl Default for Switch {
    fn default() -> Self {
        Self::new("")
    }
}
impl Deref for Switch {
    type Target = ToggleControl;
    fn deref(&self) -> &Self::Target {
        &self.control
    }
}
impl ToggleEvents for Switch {
    fn toggle(&self) {
        self.checked.set(!self.is_checked());
        self.checked_changed(true);
        self.emit_toggled();
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        color_id::ColorId,
        color_provider::ColorProvider,
        toggle_control::native::{color, render},
    };
    use gpui::{Role, Window, div, prelude::*, px};
    impl gpui::Focusable for Switch {
        fn focus_handle(&self, cx: &gpui::App) -> gpui::FocusHandle {
            super::super::toggle_control::native::focus(self, cx)
        }
    }
    impl Render for Switch {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.mounted.set(true);
            if self.tick(Instant::now()) {
                window.request_animation_frame();
            }
            let colors = ColorProvider::current(cx);
            let track = self.track_color(
                colors.get(ColorId::SwitchTrack),
                colors.get(ColorId::SwitchTrackOn),
            );
            let handle = self.handle_rect(RectF {
                x: 0.,
                y: 0.,
                width: 38.,
                height: 20.,
            });
            let indicator = div()
                .relative()
                .flex_none()
                .w(px(38.))
                .h(px(20.))
                .rounded(px(10.))
                .bg(color(track))
                .opacity(if self.is_enabled() { 1. } else { 0.5 })
                .child(
                    div()
                        .absolute()
                        .left(px(handle.x as f32))
                        .top(px(handle.y as f32))
                        .size(px(HANDLE as f32))
                        .rounded(px(8.))
                        .bg(color(colors.get(ColorId::SwitchHandle))),
                );
            render(self, indicator, Role::Switch, window, cx)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn original_handle_and_track_timings_and_restart_from_drawn_values() {
        let sw = Switch::new("");
        sw.mounted.set(true);
        sw.toggle();
        let now = Instant::now();
        assert!(sw.tick(now));
        assert_eq!(sw.handle.get(), 0.);
        assert!(sw.tick(now + Duration::from_micros(62_500)));
        assert!((sw.handle.get() - (std::f64::consts::FRAC_PI_8).sin()).abs() < 1e-12);
        assert_eq!(sw.color.get(), 0.5);
        assert_eq!(
            sw.track_color(Color::from_argb(0x44332211), Color::from_argb(0x99887766))
                .argb(),
            0x6F5E4D3C
        );
        assert!(sw.tick(now + Duration::from_millis(125)));
        assert_eq!(sw.color.get(), 1.);
        let from = sw.handle.get();
        sw.toggle();
        assert!(sw.tick(now + Duration::from_millis(126)));
        assert_eq!(sw.handle.get(), from);
        assert_eq!(sw.color.get(), 1.);
        assert!(!sw.tick(now + Duration::from_millis(376)));
        assert_eq!(sw.handle.get(), 0.);
        assert_eq!(sw.color.get(), 0.);
    }
}
