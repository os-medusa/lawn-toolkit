//! Horizontal slider from Cutefish Toolkit's ui/slider.{h,cpp}.
//!
//! Native GPUI quads and box shadows draw the handle; the original intermediate
//! Skia textures and their extra edge filtering are intentionally not emulated.
//! Pointer dragging and keys are wired to GPUI. Its synthesized taps work as
//! normal clicks; upstream's horizontal-drag vs. vertical-scroll arbitration
//! is not ported. GPUI's native touch-drag claim happens at contact-down,
//! before a direction is known.
//!
//! With GPUI enabled, initialize the app via `ui::init`, create this entity
//! with `cx.new`, and call `cx.notify()` after externally mutating it.
use super::geometry::{PointF, RectF, SizeF};

#[cfg(feature = "gpui-fast")]
const TRACK: f64 = 4.;
const HANDLE: f64 = 22.;
const SHADOW_SIGMA: f64 = 5.;
const SHADOW_OFFSET: f64 = 4.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    NoSnap,
    SnapAlways,
    SnapOnRelease,
}

pub struct Slider {
    from: f64,
    to: f64,
    step: f64,
    value: f64,
    stepped: bool,
    snap_mode: Option<SnapMode>,
    pressed: bool,
    drag_position: f64,
    grab_offset: f64,
    enabled: bool,
    preferred_width: Option<f64>,
    /// Called only on a change made by pointer or keyboard input, not by set_value.
    pub on_moved: Option<Box<dyn FnMut(f64)>>,
    /// The boolean is the new value of is_pressed (a getter in the C++ callback).
    pub on_pressed_changed: Option<Box<dyn FnMut(bool)>>,
    value_tool_tip: Option<Box<dyn Fn(f64) -> String>>,
    #[cfg(feature = "gpui-fast")]
    focus: Option<gpui::FocusHandle>,
    #[cfg(feature = "gpui-fast")]
    drag_bounds: Option<gpui::Bounds<gpui::Pixels>>,
}
impl Default for Slider {
    fn default() -> Self {
        Self::new()
    }
}
impl Slider {
    pub fn new() -> Self {
        Self {
            from: 0.,
            to: 1.,
            step: 0.,
            value: 0.,
            stepped: false,
            snap_mode: None,
            pressed: false,
            drag_position: 0.,
            grab_offset: 0.,
            enabled: true,
            preferred_width: None,
            on_moved: None,
            on_pressed_changed: None,
            value_tool_tip: None,
            #[cfg(feature = "gpui-fast")]
            focus: None,
            #[cfg(feature = "gpui-fast")]
            drag_bounds: None,
        }
    }
    pub fn set_range(&mut self, from: f64, to: f64) {
        self.from = from;
        self.to = to;
        self.set_value(self.value);
    }
    pub fn set_step_size(&mut self, step: f64) {
        self.step = step.max(0.);
    }
    pub fn set_stepped(&mut self, stepped: bool) {
        self.stepped = stepped;
    }
    pub fn set_snap_mode(&mut self, mode: SnapMode) {
        self.snap_mode = Some(mode);
    }
    fn snap_mode(&self) -> SnapMode {
        self.snap_mode.unwrap_or(if self.stepped {
            SnapMode::SnapAlways
        } else {
            SnapMode::SnapOnRelease
        })
    }
    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(self.from.min(self.to), self.from.max(self.to));
    }
    pub fn is_pressed(&self) -> bool {
        self.pressed
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled && self.pressed {
            // Disabling a control cancels its gesture, not just new input.
            // Keep the last accepted value and report the released state.
            self.pressed = false;
            #[cfg(feature = "gpui-fast")]
            {
                self.drag_bounds = None;
            }
            if let Some(f) = &mut self.on_pressed_changed {
                f(false);
            }
        }
    }
    /// Equivalent to the width in the original widget's layout hints.
    pub fn set_preferred_width(&mut self, width: Option<f64>) {
        self.preferred_width = width;
    }
    pub fn set_value_tool_tip(&mut self, text: impl Fn(f64) -> String + 'static) {
        self.value_tool_tip = Some(Box::new(text));
    }
    pub fn clear_value_tool_tip(&mut self) {
        self.value_tool_tip = None;
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: 200.,
            height: if self.stepped { 32. } else { 27. },
        }
    }
    pub fn visual_rect(&self, bounds: RectF) -> RectF {
        let reach = 3. * SHADOW_SIGMA;
        bounds.adjusted(
            -reach,
            (SHADOW_OFFSET - reach).min(0.),
            reach,
            SHADOW_OFFSET + reach,
        )
    }
    fn position(&self) -> f64 {
        if self.to == self.from {
            0.
        } else {
            ((self.value - self.from) / (self.to - self.from)).clamp(0., 1.)
        }
    }
    pub fn visual_position(&self) -> f64 {
        if self.pressed {
            self.drag_position
        } else {
            self.position()
        }
    }
    fn value_at(&self, position: f64) -> f64 {
        let value = (self.to - self.from) * position;
        if self.step <= 0. {
            self.from + value
        } else {
            self.from + (value / self.step).round() * self.step
        }
    }
    fn snap_position(&self, position: f64) -> f64 {
        let range = self.to - self.from;
        if range == 0. || self.step <= 0. {
            return position;
        }
        let step = self.step / range;
        ((position / step).round() * step).clamp(0., 1.)
    }
    pub fn handle_rect(&self, size: SizeF) -> RectF {
        RectF {
            x: (size.width - HANDLE).max(0.) * self.visual_position(),
            y: (size.height - HANDLE) / 2.,
            width: HANDLE,
            height: HANDLE,
        }
    }
    fn move_to(&mut self, value: f64) {
        let value = value.clamp(self.from.min(self.to), self.from.max(self.to));
        if value == self.value {
            return;
        }
        self.value = value;
        if let Some(f) = &mut self.on_moved {
            f(value);
        }
    }
    /// Primary-button input, with coordinates local to the allocated widget.
    pub fn pointer_press(&mut self, point: PointF, size: SizeF) {
        if !self.enabled || self.pressed {
            return;
        }
        let handle = self.handle_rect(size);
        self.pressed = true;
        if let Some(f) = &mut self.on_pressed_changed {
            f(true);
        }
        self.drag_position = self.position();
        self.grab_offset = if handle.contains(point) {
            point.x - (handle.x + HANDLE / 2.)
        } else {
            0.
        };
        self.pointer_move(point, size);
    }
    pub fn pointer_move(&mut self, point: PointF, size: SizeF) {
        if !self.pressed {
            return;
        }
        let travel = size.width - HANDLE;
        if travel <= 0. {
            return;
        }
        let mut fraction = ((point.x - self.grab_offset - HANDLE / 2.) / travel).clamp(0., 1.);
        if self.snap_mode() == SnapMode::SnapAlways {
            fraction = self.snap_position(fraction);
        }
        self.drag_position = fraction;
        self.move_to(self.value_at(fraction));
    }
    pub fn pointer_release(&mut self) {
        if !self.pressed {
            return;
        }
        self.pressed = false;
        if let Some(f) = &mut self.on_pressed_changed {
            f(false);
        }
        if self.snap_mode() == SnapMode::NoSnap {
            self.move_to(self.value_at(self.drag_position));
        }
    }
    pub fn key_press(&mut self, key: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let step = if self.step > 0. { self.step } else { 0.1 };
        let direction = if self.to >= self.from { 1. } else { -1. };
        match key {
            "left" | "down" => self.move_to(self.value - step * direction),
            "right" | "up" => self.move_to(self.value + step * direction),
            "home" => self.move_to(self.from),
            "end" => self.move_to(self.to),
            _ => return false,
        }
        true
    }
    #[cfg(any(feature = "gpui-fast", test))]
    fn tick_intervals(&self, width: f64) -> usize {
        if !self.stepped || self.step <= 0. || self.to == self.from {
            return 0;
        }
        let intervals = ((self.to - self.from).abs() / self.step).ceil();
        if intervals > 0. && intervals <= ((width - HANDLE).max(0.) / 6.).floor() {
            intervals as usize
        } else {
            0
        }
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{color_id::ColorId as Id, color_provider::ColorProvider};
    use gpui::{
        App, Bounds, BoxShadow, Context, DispatchPhase, HitboxBehavior, KeyDownEvent, MouseButton,
        MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Rgba, Window, canvas, div, fill,
        point, prelude::*, px, size,
    };

    fn rect(b: Bounds<Pixels>, x: f64, y: f64, w: f64, h: f64) -> Bounds<Pixels> {
        Bounds::new(
            b.origin + point(x.into(), y.into()),
            size(w.into(), h.into()),
        )
    }
    fn local(p: gpui::Point<Pixels>, b: Bounds<Pixels>) -> PointF {
        PointF {
            x: (p.x - b.origin.x).into(),
            y: (p.y - b.origin.y).into(),
        }
    }
    fn dimensions(b: Bounds<Pixels>) -> SizeF {
        SizeF {
            width: b.size.width.into(),
            height: b.size.height.into(),
        }
    }

    impl Slider {
        fn paint(&self, b: Bounds<Pixels>, window: &mut Window, cx: &App) {
            let sz = dimensions(b);
            let colors = ColorProvider::current(cx);
            let color = |id, opacity: f32| {
                let mut color: Rgba = colors.get(id).into();
                color.a *= opacity;
                color
            };
            let travel = (sz.width - HANDLE).max(0.);
            let centre_y = sz.height / 2.;
            let start = HANDLE / 2. - TRACK / 2.;
            let opacity = if self.enabled { 1. } else { 0.4 };
            let track = |length| rect(b, start, centre_y - TRACK / 2., length, TRACK);
            window.paint_quad(
                fill(track(travel + TRACK), color(Id::SliderTrack, opacity))
                    .corner_radii(px((TRACK / 2.) as f32)),
            );
            if self.visual_position() > 0. {
                window.paint_quad(
                    fill(
                        track(travel * self.visual_position() + TRACK),
                        color(Id::SliderTrackFilled, opacity),
                    )
                    .corner_radii(px((TRACK / 2.) as f32)),
                );
            }
            let intervals = self.tick_intervals(sz.width);
            if intervals > 0 {
                for i in 0..=intervals {
                    let x = HANDLE / 2. + travel * (i as f64 / intervals as f64).min(1.);
                    window.paint_quad(
                        fill(
                            rect(b, x - 0.5, centre_y + 12., 1., 3.),
                            color(Id::SliderTickMark, opacity),
                        )
                        .corner_radii(px(0.5)),
                    );
                }
            }
            let r = self.handle_rect(sz);
            let handle = rect(b, r.x, r.y, r.width, r.height);
            let radius = px((HANDLE / 2.) as f32);
            if self.enabled {
                let scale = window.scale_factor();
                let sigma = (10. * scale + 1.) / 3.3333 / scale;
                let shadow_id = if self.pressed {
                    Id::SliderHandleShadowPressed
                } else {
                    Id::SliderHandleShadow
                };
                window.paint_drop_shadows(
                    handle,
                    radius.into(),
                    &[BoxShadow::new(
                        px(0.),
                        px(SHADOW_OFFSET as f32),
                        color(shadow_id, 1.).into(),
                    )
                    .blur_radius(px(sigma))],
                );
            }
            let opacity = if self.enabled { 1. } else { 0.55 };
            let fill_id = if self.pressed {
                Id::SliderHandlePressed
            } else {
                Id::SliderHandle
            };
            window.paint_quad(
                fill(handle, color(fill_id, opacity))
                    .corner_radii(radius)
                    .border_widths(px(0.5))
                    .border_color(color(Id::SliderHandleBorder, opacity)),
            );
        }
    }
    impl Render for Slider {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let focus = self.focus.get_or_insert_with(|| cx.focus_handle()).clone();
            let view = cx.entity().downgrade();
            let hint = self.size_hint();
            let enabled = self.enabled;
            let focused = focus.clone();
            let tip = self.drag_bounds.and_then(|b| {
                if !self.pressed {
                    return None;
                }
                let text = self.value_tool_tip.as_ref()?(self.value);
                let handle = self.handle_rect(dimensions(b));
                let target = rect(b, handle.x, handle.y, handle.width, handle.height);
                let colors = ColorProvider::current(cx);
                let theme = colors.theme();
                let label = div()
                    .p(px(6.))
                    .rounded(px(theme.small_radius as f32))
                    .bg(Rgba::from(colors.get(Id::ToolTipBackground)))
                    .text_color(Rgba::from(theme.text))
                    .text_size(px(theme.font_size() as f32))
                    .whitespace_nowrap()
                    .shadow(vec![
                        BoxShadow::new(
                            px(0.),
                            px(0.),
                            Rgba::from(colors.get(Id::ToolTipShadow)).into(),
                        )
                        .blur_radius(px(2.75)),
                    ])
                    .child(text);
                Some(gpui::deferred(
                    gpui::anchored()
                        .attach(target, gpui::Anchor::TopCenter)
                        .anchor(gpui::Anchor::BottomCenter)
                        .offset(point(px(0.), px(-9.)))
                        .snap_to_window_with_margin(px(6.))
                        .child(label),
                ))
            });
            div()
                .id("slider")
                .w(px(self.preferred_width.unwrap_or(hint.width) as f32))
                .max_w_full()
                .h(px(hint.height as f32))
                .when(enabled, |el| el.track_focus(&focus).tab_stop(true))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if this.key_press(&event.keystroke.key) {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(
                    canvas(
                        move |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
                        move |b, hit, window, cx| {
                            let Some(entity) = view.upgrade() else {
                                return;
                            };
                            entity.read(cx).paint(b, window, cx);
                            let weak = entity.downgrade();
                            window.on_mouse_event(
                                move |event: &MouseDownEvent, phase, window, cx| {
                                    if phase == DispatchPhase::Bubble
                                        && event.button == MouseButton::Left
                                        && hit.is_hovered(window)
                                        && enabled
                                    {
                                        weak.update(cx, |this, cx| {
                                            if !this.enabled || this.pressed {
                                                return;
                                            }
                                            window.focus(&focused, cx);
                                            window.capture_pointer(hit.id);
                                            this.drag_bounds = Some(b);
                                            this.pointer_press(
                                                local(event.position, b),
                                                dimensions(b),
                                            );
                                            cx.stop_propagation();
                                            cx.notify();
                                        })
                                        .ok();
                                    }
                                },
                            );
                            let weak = entity.downgrade();
                            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                                if phase != DispatchPhase::Capture {
                                    return;
                                }
                                if let Some(e) = weak.upgrade()
                                    && e.read(cx).pressed
                                {
                                    e.update(cx, |this, cx| {
                                        this.drag_bounds = Some(b);
                                        this.pointer_move(local(event.position, b), dimensions(b));
                                        cx.notify();
                                        cx.stop_propagation();
                                    });
                                }
                            });
                            let weak = entity.downgrade();
                            window.on_mouse_event(
                                move |event: &MouseUpEvent, phase, window, cx| {
                                    if phase != DispatchPhase::Capture
                                        || event.button != MouseButton::Left
                                    {
                                        return;
                                    }
                                    if let Some(e) = weak.upgrade()
                                        && e.read(cx).pressed
                                    {
                                        e.update(cx, |this, cx| {
                                            this.pointer_release();
                                            window.release_pointer();
                                            cx.notify();
                                            cx.stop_propagation();
                                        });
                                    }
                                },
                            );
                        },
                    )
                    .size_full(),
                )
                .children(tip)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Slider;
    #[test]
    fn ticks_only_when_steps_have_six_pixels_of_travel() {
        let mut s = Slider::new();
        s.set_range(0., 10.);
        s.set_step_size(3.);
        assert_eq!(s.tick_intervals(100.), 0);
        s.set_stepped(true);
        assert_eq!(s.tick_intervals(46.), 4); // ceil(10/3) intervals, 5 marks
        assert_eq!(s.tick_intervals(45.), 0);
        s.set_range(10., 0.);
        assert_eq!(s.tick_intervals(46.), 4);
    }
}
