// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of ui/switch.{h,cpp}, using the frame timing and easing of ui/animation.cpp.
use super::{
    geometry::{Color, RectF, SizeF},
    toggle_control::{Kind, ToggleControl, ToggleEvents},
};
use std::ops::Deref;
const INDICATOR: SizeF = SizeF {
    width: 38.,
    height: 20.,
};
const HANDLE: f64 = 16.;
const HANDLE_MARGIN: f64 = 2.;

pub struct Switch {
    control: ToggleControl,
}
impl Switch {
    pub fn new(text: impl Into<String>) -> Self {
        Self { control: ToggleControl::new(text.into(), INDICATOR, 8., Kind::Switch) }
    }
    /// Update the model without emitting a user callback.
    pub fn set_checked(&self, checked: bool) { self.checked.set(checked); }
    /// Settled model geometry; in-flight paint interpolation belongs to the
    /// mounted Cutefish skin, not to a second copy inside the model.
    pub fn handle_rect(&self, rect: RectF) -> RectF {
        RectF {
            x: rect.x
                + HANDLE_MARGIN
                + (rect.width - HANDLE - 2. * HANDLE_MARGIN) * f64::from(u8::from(self.is_checked())),
            y: rect.y + (rect.height - HANDLE) / 2.,
            width: HANDLE,
            height: HANDLE,
        }
    }
    pub fn track_color(&self, from: Color, to: Color) -> Color {
        if self.is_checked() { to } else { from }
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
        self.emit_toggled();
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{controls, toggle_control::native::focus};
    use gpui::{App, Context, Focusable, Render, Window, prelude::*, px};
    impl Focusable for Switch {
        fn focus_handle(&self, cx: &App) -> gpui::FocusHandle { focus(self, cx) }
    }
    impl Render for Switch {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let entity = cx.weak_entity();
            let pad = self.padding();
            controls::switch("toggle-control", self.text().to_string(), self.is_checked(), !self.is_enabled(), cx)
                .pl(px(pad.left as f32)).pr(px(pad.right as f32)).pt(px(pad.top as f32)).pb(px(pad.bottom as f32))
                .min_h(px((20. + pad.vertical()) as f32))
                .track_focus(&focus(self, cx))
                .on_change(move |checked, _, _, cx| {
                    let _ = entity.update(cx, |s, cx| {
                        s.set_checked(checked);
                        s.emit_toggled();
                        cx.notify();
                    });
                })
        }
    }
}

#[cfg(all(test, feature = "gpui-fast"))]
mod tests {
    use crate::ui::controls::Motion;
    use std::time::{Duration, Instant};
    #[test]
    fn skin_samples_original_timings_and_reverses_from_drawn_values() {
        let mut motion = Motion::new(false);
        let now = Instant::now();
        motion.retarget(true, now);
        let half = now + Duration::from_micros(62_500);
        let (position, color, active) = motion.sample(half);
        assert!(active);
        assert!((position - std::f64::consts::FRAC_PI_8.sin()).abs() < 1e-12);
        assert_eq!(color, 0.5);
        motion.retarget(false, half);
        assert_eq!(motion.sample(half), (position, color, true));
        let (position, color, active) = motion.sample(half + Duration::from_millis(250));
        assert!(!active);
        assert_eq!((position, color), (0., 0.));
    }
}
