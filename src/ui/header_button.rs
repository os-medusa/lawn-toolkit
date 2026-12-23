// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cutefish's pointer-operated title-bar button; subscribes to ButtonClicked.
use super::{
    geometry::{Color, RectF, SizeF},
    theme::Theme,
    window_controls::{self, State},
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateAlphas {
    pub hovered: f64,
    pub pressed: f64,
}
#[derive(Clone, Debug)]
pub(crate) struct PointerButton {
    pub(crate) enabled: bool,
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
}
impl Default for PointerButton {
    fn default() -> Self {
        Self {
            enabled: true,
            hovered: false,
            pressed: false,
        }
    }
}
impl PointerButton {
    pub(crate) fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.hovered = false;
            self.pressed = false;
        }
    }
    #[cfg(feature = "gpui-fast")]
    pub(crate) fn release(&mut self, inside: bool) -> bool {
        std::mem::take(&mut self.pressed) && inside && self.enabled
    }
}
pub struct HeaderButton {
    artwork: String,
    glyph: String,
    glyph_size: f64,
    size: f64,
    pointer: PointerButton,
    checked: bool,
    highlighted: bool,
    window_control: bool,
    group_hovered: bool,
    segment: bool,
    visible: bool,
    glyph_color: Option<Color>,
    light: PlateAlphas,
    dark: PlateAlphas,
    header_dark_mode: Option<bool>,
    #[cfg(feature = "gpui-fast")]
    pub(super) on_clicked: Option<native::Click>,
    #[cfg(feature = "gpui-fast")]
    pub(super) maximize_artwork: bool,
    #[cfg(feature = "gpui-fast")]
    pub(super) grouped: bool,
    #[cfg(feature = "gpui-fast")]
    activation_subscription: Option<gpui::Subscription>,
    #[cfg(feature = "gpui-fast")]
    in_window_header: bool,
    #[cfg(feature = "gpui-fast")]
    press_position: Option<gpui::Point<gpui::Pixels>>,
}
impl Default for HeaderButton {
    fn default() -> Self {
        Self::new("", 32.)
    }
}
impl HeaderButton {
    pub fn new(artwork: impl Into<String>, size: f64) -> Self {
        Self {
            artwork: artwork.into(),
            glyph: String::new(),
            glyph_size: 16.,
            size,
            pointer: PointerButton::default(),
            checked: false,
            highlighted: false,
            window_control: false,
            group_hovered: false,
            segment: false,
            visible: true,
            glyph_color: None,
            light: PlateAlphas {
                hovered: 0.11,
                pressed: 0.21,
            },
            dark: PlateAlphas {
                hovered: 0.12,
                pressed: 0.06,
            },
            header_dark_mode: None,
            #[cfg(feature = "gpui-fast")]
            on_clicked: None,
            #[cfg(feature = "gpui-fast")]
            maximize_artwork: false,
            #[cfg(feature = "gpui-fast")]
            grouped: false,
            #[cfg(feature = "gpui-fast")]
            activation_subscription: None,
            #[cfg(feature = "gpui-fast")]
            in_window_header: false,
            #[cfg(feature = "gpui-fast")]
            press_position: None,
        }
    }
    pub fn artwork(&self) -> &str {
        &self.artwork
    }
    pub fn set_artwork(&mut self, value: impl Into<String>) {
        self.artwork = value.into();
    }
    pub fn set_glyph(&mut self, name: impl Into<String>, size: f64) {
        self.glyph = name.into();
        self.glyph_size = size;
    }
    pub fn set_checked(&mut self, value: bool) {
        self.checked = value
    }
    pub fn is_checked(&self) -> bool {
        self.checked
    }
    pub fn set_highlighted(&mut self, value: bool) {
        self.highlighted = value
    }
    pub fn set_plate_alphas(&mut self, light: PlateAlphas, dark: PlateAlphas) {
        self.light = light;
        self.dark = dark;
    }
    pub fn set_glyph_color(&mut self, color: Option<Color>) {
        self.glyph_color = color;
    }
    pub fn set_window_control(&mut self, value: bool) {
        self.window_control = value;
    }
    pub fn set_group_hovered(&mut self, value: bool) {
        self.group_hovered = value;
    }
    pub fn set_segment(&mut self, value: bool) {
        self.segment = value;
    }
    pub fn is_visible(&self) -> bool {
        self.visible
    }
    pub fn set_visible(&mut self, value: bool) {
        self.visible = value;
        if !value {
            self.pointer.pressed = false;
            self.pointer.hovered = false;
        }
    }
    pub fn is_enabled(&self) -> bool {
        self.pointer.enabled
    }
    pub fn set_enabled(&mut self, value: bool) {
        self.pointer.enable(value)
    }
    pub fn set_header_dark_mode(&mut self, value: Option<bool>) {
        self.header_dark_mode = value
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: self.size,
            height: self.size,
        }
    }
    pub fn visual_rect(&self, bounds: RectF, theme: &Theme) -> RectF {
        if !self.window_control {
            return bounds;
        }
        window_controls::visual_rect(
            bounds,
            &State {
                artwork: &self.artwork,
                colored: theme.colored_window_controls,
                ..Default::default()
            },
        )
    }
    pub fn plate_alpha(&self, dark: bool) -> f64 {
        if !self.pointer.enabled {
            return 0.;
        }
        let a = if dark { self.dark } else { self.light };
        if self.pointer.pressed || self.checked {
            a.pressed
        } else if self.pointer.hovered || self.highlighted {
            a.hovered
        } else {
            0.
        }
    }
    pub fn segment_alpha(&self) -> f64 {
        if !self.pointer.enabled {
            0.
        } else if self.pointer.pressed || self.checked {
            0.08
        } else if self.pointer.hovered || self.highlighted {
            0.04
        } else {
            0.
        }
    }
    #[cfg(feature = "gpui-fast")]
    pub fn set_in_window_header(&mut self, in_header: bool) {
        self.in_window_header = in_header;
    }
    #[cfg(feature = "gpui-fast")]
    pub(super) fn set_layout_size(&mut self, size: f64) {
        self.size = size
    }
    /// Device-pixel square centered on the original icon, with matching parity.
    pub fn plate_geometry(&self, scale: f64) -> (f64, f64) {
        let glyph = if self.glyph.is_empty() {
            24.
        } else {
            self.glyph_size
        };
        let icon_side = (glyph * scale).round() as i64;
        let mut plate =
            (self.size * scale).round() as i64 - 2 * (self.size * 0.1 * scale).round() as i64;
        if (plate - icon_side) % 2 != 0 {
            plate -= 1;
        }
        let origin =
            (((self.size - glyph) / 2.).round() * scale).round() + (icon_side - plate) as f64 / 2.;
        (origin / scale, plate as f64 / scale)
    }
}
#[cfg(feature = "gpui-fast")]
pub(super) mod native {
    use super::*;
    use crate::ui::{
        button::ButtonClicked,
        color_id::ColorId,
        color_provider::ColorProvider,
        theme::Theme,
        window_controls::{self, State},
    };
    use gpui::{
        App, Context, Div, EventEmitter, MouseButton, Render, Rgba, Role, Stateful, Window, div,
        prelude::*, px,
    };
    use std::rc::Rc;
    pub type Click = Rc<dyn Fn(&mut Window, &mut App)>;
    pub(in crate::ui) trait PointerView:
        EventEmitter<ButtonClicked> + 'static
    {
        fn pointer(&mut self) -> &mut PointerButton;
        fn pressed_at(&mut self, _position: gpui::Point<gpui::Pixels>) {}
        fn clicked(&mut self, _window: &mut Window, _cx: &mut Context<Self>)
        where
            Self: Sized,
        {
        }
    }
    pub(in crate::ui) fn interactive<T: PointerView>(
        el: Div,
        label: String,
        enabled: bool,
        cx: &Context<T>,
    ) -> Stateful<Div> {
        let el = el
            .id("image-button")
            .role(Role::Button)
            .aria_label(label)
            .aria_disabled(!enabled);
        // View::viewAt skips disabled buttons; let the enclosing header
        // receive that press like any other empty part of the bar.
        if !enabled {
            return el;
        }
        // Down/up on an enabled button must not also drag the containing header.
        let el = el.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |s, event: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                if s.pointer().enabled {
                    s.pointer().pressed = true;
                    s.pressed_at(event.position);
                    cx.notify();
                }
            }),
        );
        el.on_hover(cx.listener(|s, v, _, cx| {
            s.pointer().hovered = *v;
            cx.notify();
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|s, _, window, cx| {
                if s.pointer().release(true) {
                    cx.emit(ButtonClicked);
                    s.clicked(window, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|s, _, _, cx| {
                if s.pointer().pressed {
                    s.pointer().release(false);
                    cx.notify();
                }
            }),
        )
    }
    impl EventEmitter<ButtonClicked> for HeaderButton {}
    impl PointerView for HeaderButton {
        fn pressed_at(&mut self, position: gpui::Point<gpui::Pixels>) {
            self.press_position = Some(position);
        }
        fn pointer(&mut self) -> &mut PointerButton {
            &mut self.pointer
        }
        fn clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            if let Some(callback) = &self.on_clicked {
                callback(window, cx);
            }
        }
    }
    impl Render for HeaderButton {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if !self.visible {
                return div().into_any_element();
            }
            if self.activation_subscription.is_none() {
                self.activation_subscription =
                    Some(cx.observe_window_activation(window, |_, _, cx| cx.notify()));
            }
            let dark = self
                .header_dark_mode
                .unwrap_or(Theme::current(cx).dark_mode);
            let provider = ColorProvider::current_for_mode(dark, cx);
            let active = window.is_window_active();
            let artwork = if self.maximize_artwork && window.is_maximized() {
                "restore"
            } else {
                self.artwork.as_str()
            };
            let label = if self.glyph.is_empty() {
                artwork
            } else {
                &self.glyph
            }
            .to_owned();
            let mut el = div().relative().flex().items_center().justify_center();
            el = if self.grouped {
                el.size_full()
            } else {
                el.size(px(self.size as f32)).flex_shrink_0()
            };
            if self.window_control {
                let colored = Theme::current(cx).colored_window_controls;
                el = el.child(window_controls::control(
                    &State {
                        artwork,
                        colored,
                        dark,
                        active,
                        enabled: self.is_enabled(),
                        hovered: self.pointer.hovered || (colored && self.group_hovered),
                        pressed: self.pointer.pressed || self.checked,
                    },
                    self.size,
                    provider,
                ));
            } else if self.segment {
                if !self.grouped && self.segment_alpha() > 0. {
                    el = el.bg(Rgba::from(
                        Color::rgb(if dark { 0xffffff } else { 0 })
                            .with_alpha(self.segment_alpha()),
                    ));
                }
                el = el.children(window_controls::native::glyph(
                    &self.glyph,
                    self.glyph_size * f64::from(window.scale_factor()),
                    self.glyph_size,
                    window_controls::ink_color(dark, active || self.pointer.hovered),
                    if self.is_enabled() { 1. } else { 0.35 },
                ));
            } else {
                let tint = provider.get(ColorId::HeaderButtonTint);
                if self.plate_alpha(dark) > 0. {
                    let (start, plate) = self.plate_geometry(f64::from(window.scale_factor()));
                    el = el.child(
                        div()
                            .absolute()
                            .left(px(start as f32))
                            .top(px(start as f32))
                            .size(px(plate as f32))
                            .rounded_full()
                            .bg(Rgba::from(tint.with_alpha(self.plate_alpha(dark)))),
                    );
                }
                let (name, side) = if self.glyph.is_empty() {
                    (format!("window-{artwork}"), 24.)
                } else {
                    (self.glyph.clone(), self.glyph_size)
                };
                let origin = ((self.size - side) / 2.).round() as f32;
                if let Some(glyph) = window_controls::native::glyph(
                    &name,
                    side * f64::from(window.scale_factor()),
                    side,
                    self.glyph_color.unwrap_or(tint),
                    if !self.is_enabled() {
                        0.35
                    } else if active {
                        1.
                    } else {
                        0.6
                    },
                ) {
                    el = el.child(glyph.absolute().left(px(origin)).top(px(origin)));
                }
            }
            if self.in_window_header {
                let owner = cx.weak_entity();
                // Window::pressMovesWindow ungrabs the control after movement
                // beyond 8 points on either axis (not Euclidean distance).
                el = el.child(
                    gpui::canvas(
                        |_, _, _| (),
                        move |_, _, window, _| {
                            window.on_mouse_event(
                                move |event: &gpui::MouseMoveEvent, phase, window, cx| {
                                    if !phase.capture() || window.is_fullscreen() {
                                        return;
                                    }
                                    let Some(entity) = owner.upgrade() else {
                                        return;
                                    };
                                    let state = entity.read(cx);
                                    let Some(start) =
                                        state.press_position.filter(|_| state.pointer.pressed)
                                    else {
                                        return;
                                    };
                                    if (event.position.x - start.x).abs() <= px(8.)
                                        && (event.position.y - start.y).abs() <= px(8.)
                                    {
                                        return;
                                    }
                                    entity.update(cx, |s, cx| {
                                        s.pointer.release(false);
                                        s.press_position = None;
                                        cx.notify();
                                    });
                                    window.start_window_move();
                                    cx.stop_propagation();
                                },
                            );
                        },
                    )
                    .absolute()
                    .inset_0(),
                );
            }
            interactive(el, label, self.is_enabled(), cx).into_any_element()
        }
    }
}
