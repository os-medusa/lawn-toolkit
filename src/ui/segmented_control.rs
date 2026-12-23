// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of ui/segmented_control.{h,cpp}. One focus stop per item; Space
//! picks on release. Programmatic changes never call on_current_changed.
use super::{
    color_id::ColorId,
    color_mixer::ColorRecipe,
    geometry::{PointF, RectF, SizeF},
    theme::Theme,
};
use std::{
    f64::consts::{E, TAU},
    time::{Duration, Instant},
};

const SEGMENTED_HEIGHT: f64 = 32.0;
const TAB_HEIGHT: f64 = 38.0;
const SEGMENTED_PADDING: f64 = 2.0;
const PLATE_INSET: f64 = 2.0;
const PRESS_DELAY: Duration = Duration::from_millis(50);
const GLIDE_RESPONSE: f64 = 0.15;
const STRETCH: f64 = 0.08;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Segmented,
    Tabs,
}

#[derive(Default)]
struct Glide {
    target: Option<f64>,
    velocity: f64,
    last_frame: Option<Instant>,
}
impl Glide {
    fn start(&mut self, target: f64) {
        // Changing direction keeps the velocity and previous frame time.
        self.target = Some(target);
    }
    fn stop(&mut self) {
        *self = Self::default();
    }
    fn tick(&mut self, position: f64, now: Instant) -> Option<(f64, f64)> {
        let target = self.target?;
        let seconds = self.last_frame.replace(now).map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f64()
        });
        let omega = TAU / GLIDE_RESPONSE;
        let offset = position - target;
        let coefficient = self.velocity + omega * offset;
        let decay = (-omega * seconds).exp();
        let next = (offset + coefficient * seconds) * decay;
        self.velocity = (coefficient - omega * (offset + coefficient * seconds)) * decay;
        if next.abs() < 1e-3 && self.velocity.abs() < 1e-2 {
            self.stop();
            return Some((target, 0.0));
        }
        Some((
            target + next,
            STRETCH * (self.velocity.abs() / (omega / E)).min(1.0),
        ))
    }
}

pub struct SegmentedControl {
    items: Vec<String>,
    style: Style,
    current: usize,
    pressed: Option<usize>,
    press_deadline: Option<Instant>,
    press_shown: bool,
    content_height: f64,
    plate_inset: f64,
    font_size: f64,
    track_color: Option<ColorRecipe>,
    plate_position: f64,
    plate_stretch: f64,
    glide: Glide,
    has_frame_source: bool,
    enabled: bool,
    pub on_current_changed: Option<Box<dyn FnMut(usize)>>,
    #[cfg(feature = "gpui-fast")]
    focus: Vec<(gpui::FocusHandle, gpui::Subscription)>,
}

impl SegmentedControl {
    pub fn new(items: Vec<String>, style: Style) -> Self {
        Self {
            items,
            style,
            current: 0,
            pressed: None,
            press_deadline: None,
            press_shown: false,
            content_height: if style == Style::Segmented {
                SEGMENTED_HEIGHT
            } else {
                TAB_HEIGHT
            },
            plate_inset: PLATE_INSET,
            font_size: 0.0,
            track_color: None,
            plate_position: 0.0,
            plate_stretch: 0.0,
            glide: Glide::default(),
            has_frame_source: false,
            enabled: true,
            on_current_changed: None,
            #[cfg(feature = "gpui-fast")]
            focus: Vec::new(),
        }
    }
    /// The tab-bar variant of the same control (Cutefish TabBar).
    pub fn tab_bar(items: Vec<String>) -> Self {
        Self::new(items, Style::Tabs)
    }
    pub fn count(&self) -> usize {
        self.items.len()
    }
    pub fn current_index(&self) -> usize {
        self.current
    }
    pub fn is_gliding(&self) -> bool {
        self.glide.target.is_some()
    }
    pub fn set_items(&mut self, items: Vec<String>) {
        self.items = items;
        self.current = self.current.min(self.items.len().saturating_sub(1));
        self.pressed = None;
        self.press_deadline = None;
        self.press_shown = false;
        self.glide.stop();
        self.plate_position = self.current as f64;
        self.plate_stretch = 0.0;
        #[cfg(feature = "gpui-fast")]
        self.focus.clear();
    }
    pub fn set_current_index(&mut self, index: usize, animated: bool) {
        if index >= self.count() || index == self.current {
            return;
        }
        self.move_to(index, animated && self.has_frame_source);
    }
    pub fn set_content_height(&mut self, height: f64) {
        self.content_height = height;
    }
    pub fn set_plate_inset(&mut self, inset: f64) {
        self.plate_inset = inset;
    }
    pub fn set_font_size(&mut self, size: f64) {
        self.font_size = size;
    }
    pub fn set_track_color(&mut self, color: Option<ColorRecipe>) {
        self.track_color = color;
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.set_pressed(None, Instant::now());
        }
    }
    pub fn padding(&self) -> f64 {
        if self.style == Style::Segmented {
            SEGMENTED_PADDING
        } else {
            0.0
        }
    }
    /// Sum of unelided label widths, not max width times count.
    pub fn size_hint(&self, theme: &Theme, mut measure_label: impl FnMut(&str) -> f64) -> SizeF {
        let width: f64 = self.items.iter().map(|s| measure_label(s)).sum();
        SizeF {
            width: width + 2.0 * self.padding() + theme.small_spacing,
            height: self.content_height + 2.0 * self.padding(),
        }
    }
    pub fn item_rect(&self, index: usize, bounds: RectF) -> RectF {
        let p = self.padding();
        let inner = bounds.adjusted(p, p, -p, -p);
        let w = if self.count() > 0 {
            inner.width / self.count() as f64
        } else {
            0.0
        };
        RectF {
            x: inner.x + w * index as f64,
            y: inner.y,
            width: w,
            height: inner.height,
        }
    }
    pub fn item_at(&self, point: PointF, bounds: RectF) -> Option<usize> {
        (0..self.count()).find(|&i| self.item_rect(i, bounds).contains(point))
    }
    pub fn plate_rect(&self, bounds: RectF) -> RectF {
        plate_rect(
            bounds,
            self.count(),
            self.padding(),
            self.plate_inset,
            self.plate_position,
            self.plate_stretch,
        )
    }
    fn move_to(&mut self, index: usize, animated: bool) {
        self.current = index;
        if !animated || (self.plate_position - index as f64).abs() < 1e-6 {
            self.glide.stop();
            self.plate_position = index as f64;
            self.plate_stretch = 0.0;
        } else {
            self.glide.start(index as f64);
        }
    }
    fn pick(&mut self, index: usize) {
        if index >= self.count() || index == self.current {
            return;
        }
        self.move_to(index, true);
        if let Some(f) = &mut self.on_current_changed {
            f(index);
        }
    }
    fn set_pressed(&mut self, index: Option<usize>, now: Instant) {
        if self.pressed == index {
            return;
        }
        self.pressed = index;
        self.press_shown = false;
        self.press_deadline = index.map(|_| now + PRESS_DELAY);
    }
    pub fn press(&mut self, index: Option<usize>, now: Instant) {
        if self.enabled {
            self.set_pressed(index.filter(|i| *i < self.count()), now);
        }
    }
    pub fn release(&mut self, index: Option<usize>, now: Instant) {
        let pressed = self.pressed;
        self.set_pressed(None, now);
        if self.enabled
            && let Some(i) = pressed
            && index == Some(i)
        {
            self.pick(i);
        }
    }
    pub fn tick(&mut self, now: Instant) {
        self.has_frame_source = true;
        if self.press_deadline.is_some_and(|t| now >= t) {
            self.press_deadline = None;
            self.press_shown = true;
        }
        if let Some((position, stretch)) = self.glide.tick(self.plate_position, now) {
            self.plate_position = position;
            self.plate_stretch = stretch;
        }
    }
    pub fn text_color_id(&self, index: usize) -> ColorId {
        if !self.enabled {
            ColorId::DisabledText
        } else if self.pressed == Some(index) && self.press_shown {
            ColorId::SegmentedControlTextPressed
        } else {
            ColorId::Text
        }
    }
}

fn plate_rect(
    bounds: RectF,
    count: usize,
    padding: f64,
    inset: f64,
    position: f64,
    stretch: f64,
) -> RectF {
    if count == 0 {
        return RectF::default();
    }
    let inner = bounds.adjusted(padding, padding, -padding, -padding);
    let width = inner.width / count as f64;
    let grown = width * (1.0 + stretch);
    let x = inner
        .x
        .max((inner.x + width * position - (grown - width) / 2.0).min(inner.right() - grown));
    RectF {
        x,
        y: inner.y,
        width: grown,
        height: inner.height,
    }
    .adjusted(inset, inset, -inset, -inset)
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{color_provider::ColorProvider, geometry::Color};
    use gpui::{
        Bounds, BoxShadow, Context, Hsla, KeyDownEvent, KeyUpEvent, MouseButton, Render, Rgba,
        Window, canvas, div, fill, point, prelude::*, px, size,
    };

    fn hsla(c: Color) -> Hsla {
        Rgba::from(c).into()
    }
    impl Render for SegmentedControl {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.tick(cx.background_executor().now());
            if self.is_gliding() || self.press_deadline.is_some() {
                window.request_animation_frame();
            }
            while self.focus.len() < self.count() {
                let i = self.focus.len();
                let handle = cx.focus_handle().tab_stop(true);
                let subscription = cx.on_blur(&handle, window, move |this, _, cx| {
                    if this.pressed == Some(i) {
                        this.set_pressed(None, cx.background_executor().now());
                        cx.notify();
                    }
                });
                self.focus.push((handle, subscription));
            }
            let colors = ColorProvider::current(cx);
            let theme = colors.theme();
            let style = self.style;
            let tab_radius = theme.small_radius + 2.0;
            let font = if self.font_size <= 0.0 {
                theme.font_size()
            } else {
                self.font_size
            };
            let track = if style == Style::Segmented {
                self.track_color.as_ref().map_or_else(
                    || colors.get(ColorId::SegmentedControlTrack),
                    |r| r.resolve(colors),
                )
            } else {
                colors.get(ColorId::SegmentedTabBackground)
            };
            let plate = hsla(colors.get(ColorId::SegmentedControlPlate));
            let shadow = colors.get(if style == Style::Segmented {
                ColorId::SegmentedControlPlateShadow
            } else {
                ColorId::SegmentedTabPlateShadow
            });
            let (count, pad, inset, position, stretch) = (
                self.count(),
                self.padding(),
                self.plate_inset,
                self.plate_position,
                self.plate_stretch,
            );
            let drawn = canvas(
                |_, _, _| (),
                move |b, (), win, _| {
                    // Draw against actual GPUI layout bounds, not the preferred width.
                    let local = RectF {
                        x: 0.0,
                        y: 0.0,
                        width: f32::from(b.size.width) as f64,
                        height: f32::from(b.size.height) as f64,
                    };
                    let track_radius = if style == Style::Segmented {
                        local.height / 2.0
                    } else {
                        tab_radius
                    };
                    win.paint_quad(fill(b, hsla(track)).corner_radii(px(track_radius as f32)));
                    let rect = plate_rect(local, count, pad, inset, position, stretch);
                    if rect.width <= 0.0 || rect.height <= 0.0 {
                        return;
                    }
                    let highlight = Bounds::new(
                        b.origin + point(px(rect.x as f32), px(rect.y as f32)),
                        size(px(rect.width as f32), px(rect.height as f32)),
                    );
                    let radius = if style == Style::Segmented {
                        rect.height / 2.0
                    } else {
                        (tab_radius - inset).max(0.0)
                    };
                    if shadow.a > 0 {
                        let (y, blur) = if style == Style::Segmented {
                            (1.0, 1.2)
                        } else {
                            (0.0, 0.9)
                        };
                        win.paint_drop_shadows(
                            highlight,
                            px(radius as f32).into(),
                            &[BoxShadow::new(px(0.0), px(y), hsla(shadow)).blur_radius(px(blur))],
                        );
                    }
                    win.paint_quad(fill(highlight, plate).corner_radii(px(radius as f32)));
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            let mut root = div()
                .id("segmented-control")
                .relative()
                .flex()
                .flex_row()
                .w_full()
                .h(px((self.content_height + 2.0 * pad) as f32))
                .p(px(pad as f32))
                .text_size(px((((font * 100.0 + 0.5).floor() / 100.0).round()) as f32))
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.pressed.is_some() {
                            this.release(None, cx.background_executor().now());
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.pressed.is_some() {
                            this.release(None, cx.background_executor().now());
                            cx.notify();
                        }
                    }),
                )
                .child(drawn);
            if !theme.font_family.is_empty() {
                root = root.font_family(theme.font_family.clone());
            }
            for (i, label) in self.items.iter().enumerate() {
                let mut segment = div()
                    .id(("segment", i))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .text_color(hsla(colors.get(self.text_color_id(i))))
                    .child(div().min_w_0().truncate().child(label.clone()));
                if self.enabled {
                    segment = segment
                        .track_focus(&self.focus[i].0)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.focus[i].0.focus(window, cx);
                                this.press(Some(i), cx.background_executor().now());
                                cx.notify();
                                cx.stop_propagation();
                            }),
                        )
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.release(Some(i), cx.background_executor().now());
                                cx.notify();
                                cx.stop_propagation();
                            }),
                        )
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            // In Cutefish's window, Tab/Shift+Tab traverse focus stops.
                            let modifiers = &event.keystroke.modifiers;
                            if event.keystroke.key == "tab"
                                && !modifiers.alt
                                && !modifiers.control
                                && !modifiers.platform
                                && !modifiers.function
                            {
                                if modifiers.shift {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                                cx.stop_propagation();
                                return;
                            }
                            if event.keystroke.key == "space"
                                && !event.keystroke.modifiers.modified()
                            {
                                this.press(Some(i), cx.background_executor().now());
                                cx.notify();
                                cx.stop_propagation();
                            }
                        }))
                        .on_key_up(cx.listener(move |this, event: &KeyUpEvent, _, cx| {
                            if event.keystroke.key == "space" && this.pressed == Some(i) {
                                this.release(Some(i), cx.background_executor().now());
                                cx.notify();
                                cx.stop_propagation();
                            }
                        }));
                }
                root = root.child(segment);
            }
            root
        }
    }
}
