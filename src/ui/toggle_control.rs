// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Common state, layout and input from ui/toggle_control.{h,cpp}.
use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;

use super::{
    geometry::{Margins, RectF, SizeF},
    theme::Theme,
};

type ToggledCallback = Rc<dyn Fn(bool)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Button,
    Switch,
}

/// All three widgets dereference to this base. When modifying a mounted GPUI
/// entity, call `cx.notify()` after the update, as with any GPUI view.
pub struct ToggleControl {
    text: RefCell<String>,
    indicator: SizeF,
    default_padding: f64,
    kind: Kind,
    custom_padding: Cell<Option<Margins>>,
    pub(super) checked: Cell<bool>,
    pressed: Cell<bool>,
    hovered: Cell<bool>,
    enabled: Cell<bool>,
    on_toggled: RefCell<Option<ToggledCallback>>,
    #[cfg(feature = "gpui-fast")]
    focus: std::cell::OnceCell<gpui::FocusHandle>,
    #[cfg(feature = "gpui-fast")]
    focus_observers: std::cell::OnceCell<[gpui::Subscription; 2]>,
}

impl ToggleControl {
    pub(super) fn new(text: String, indicator: SizeF, padding: f64, kind: Kind) -> Self {
        Self {
            text: RefCell::new(text),
            indicator,
            default_padding: padding,
            kind,
            custom_padding: Cell::new(None),
            checked: Cell::new(false),
            pressed: Cell::new(false),
            hovered: Cell::new(false),
            enabled: Cell::new(true),
            on_toggled: RefCell::new(None),
            #[cfg(feature = "gpui-fast")]
            focus: Default::default(),
            #[cfg(feature = "gpui-fast")]
            focus_observers: Default::default(),
        }
    }
    pub fn text(&self) -> Ref<'_, str> {
        Ref::map(self.text.borrow(), String::as_str)
    }
    pub fn set_text(&self, text: impl Into<String>) {
        *self.text.borrow_mut() = text.into();
    }
    pub fn set_padding(&self, padding: Margins) {
        self.custom_padding.set(Some(padding));
    }
    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }
    pub fn is_pressed(&self) -> bool {
        self.pressed.get()
    }
    pub fn is_hovered(&self) -> bool {
        self.hovered.get()
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled.get()
    }
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
        if !enabled {
            self.pressed.set(false);
            self.hovered.set(false);
        }
    }
    pub fn on_toggled(&self, callback: impl Fn(bool) + 'static) {
        *self.on_toggled.borrow_mut() = Some(Rc::new(callback));
    }
    pub(super) fn emit_toggled(&self) {
        let callback = self.on_toggled.borrow().clone();
        if let Some(cb) = callback {
            cb(self.is_checked());
        }
    }
    pub fn padding(&self) -> Margins {
        self.custom_padding.get().unwrap_or_else(|| {
            let horizontal = self.default_padding;
            let vertical = if self.centered_switch() {
                0.0
            } else {
                horizontal
            };
            Margins {
                left: horizontal,
                top: vertical,
                right: horizontal,
                bottom: vertical,
            }
        })
    }
    fn centered_switch(&self) -> bool {
        self.kind == Kind::Switch && self.text().is_empty()
    }
    pub fn size_hint(&self, label: SizeF, theme: &Theme) -> SizeF {
        let pad = self.padding();
        if self.text().is_empty() {
            return SizeF {
                width: self.indicator.width + pad.horizontal(),
                height: self.indicator.height + pad.vertical(),
            };
        }
        SizeF {
            width: pad.left + self.indicator.width + theme.medium_spacing + label.width + pad.right,
            height: self.indicator.height.max(label.height) + pad.vertical(),
        }
    }
    pub fn indicator_rect(&self, bounds: SizeF) -> RectF {
        let pad = self.padding();
        let available = bounds.width - pad.horizontal();
        let x = if self.centered_switch() {
            pad.left + (available - self.indicator.width) / 2.0
        } else {
            pad.left
        };
        let y = pad.top + (bounds.height - pad.vertical() - self.indicator.height) / 2.0;
        RectF {
            x,
            y,
            width: self.indicator.width,
            height: self.indicator.height,
        }
    }
}

/// The virtual toggle() and the shared pointer / keyboard handlers. A press
/// never changes the value: it is committed only on an inside release or a
/// Space release following an unmodified Space press.
pub trait ToggleEvents: std::ops::Deref<Target = ToggleControl> {
    fn toggle(&self);
    fn pointer_enter(&self) {
        if self.is_enabled() {
            self.hovered.set(true);
        }
    }
    fn pointer_leave(&self) {
        self.hovered.set(false);
    }
    fn pointer_press(&self, left_button: bool) -> bool {
        if !left_button || !self.is_enabled() {
            return false;
        }
        self.pressed.set(true);
        true
    }
    fn pointer_release(&self, inside: bool) -> bool {
        if !self.pressed.replace(false) {
            return false;
        }
        if inside && self.is_enabled() {
            self.toggle();
        }
        true
    }
    fn key_press(&self, space: bool, no_modifiers: bool) -> bool {
        if !self.is_enabled() || !space || !no_modifiers {
            return false;
        }
        self.pressed.set(true);
        true
    }
    fn key_release(&self, space: bool) -> bool {
        if !space || !self.is_enabled() || !self.pressed.replace(false) {
            return false;
        }
        self.toggle();
        true
    }
}

#[cfg(feature = "gpui-fast")]
pub(super) mod native {
    use super::{Kind, ToggleEvents};
    use crate::ui::{geometry::Color, theme::Theme};
    use gpui::{
        AnyElement, App, Context, Div, FocusHandle, KeyDownEvent, KeyUpEvent, MouseButton, Render,
        Rgba, Role, Toggled, Window, div, prelude::*, px,
    };
    pub(crate) fn color(c: Color) -> Rgba {
        c.into()
    }
    pub(crate) fn focus<T: ToggleEvents>(widget: &T, cx: &App) -> FocusHandle {
        widget
            .focus
            .get_or_init(|| cx.focus_handle().tab_stop(true))
            .clone()
    }
    pub(crate) fn render<T: ToggleEvents + Render>(
        this: &T,
        indicator: Div,
        role: Role,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> AnyElement {
        let pad = this.padding();
        let enabled = this.is_enabled();
        let focus = focus(this, cx);
        this.focus_observers.get_or_init(|| {
            [
                cx.on_focus(&focus, window, |_, _, cx| cx.notify()),
                cx.on_blur(&focus, window, |_, _, cx| cx.notify()),
            ]
        });
        let theme = Theme::current(cx);
        let text = this.text().to_string();
        let mut root = div()
            .id("toggle-control")
            .flex()
            .flex_row()
            .items_center()
            .role(role)
            .aria_label(text.clone())
            .aria_toggled(if this.is_checked() {
                Toggled::True
            } else {
                Toggled::False
            })
            .aria_disabled(!enabled)
            .pl(px(pad.left as f32))
            .pr(px(pad.right as f32))
            .pt(px(pad.top as f32))
            .pb(px(pad.bottom as f32))
            .min_h(px((this.indicator.height + pad.vertical()) as f32));
        if this.centered_switch() {
            root = root.justify_center();
        }
        root = root.child(indicator);
        if !text.is_empty() {
            let opacity = if !enabled && this.kind == Kind::Switch {
                0.5 * 0.6
            } else {
                1.0
            };
            let mut label = div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(theme.font_size().round() as f32))
                .text_color(color(if enabled {
                    theme.text
                } else {
                    theme.disabled_text
                }))
                .opacity(opacity);
            if !theme.font_family.is_empty() {
                label = label.font_family(theme.font_family.clone());
            }
            root = root
                .gap(px(theme.medium_spacing as f32))
                .child(label.child(text));
        }
        if enabled {
            let focus = focus.tab_stop(true);
            root = root
                .track_focus(&focus)
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.pointer_enter();
                    } else {
                        this.pointer_leave();
                    }
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if this.pointer_press(true) {
                            window.focus(&focus, cx);
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }),
                )
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if this.key_press(
                        event.keystroke.key == "space",
                        event.keystroke.modifiers == Default::default(),
                    ) {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| {
                    if this.key_release(event.keystroke.key == "space") {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }));
            for button in MouseButton::all() {
                root = root
                    .on_mouse_up(
                        button,
                        cx.listener(|this, _, _, cx| {
                            if this.pointer_release(true) {
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_up_out(
                        button,
                        cx.listener(|this, _, _, cx| {
                            if this.pointer_release(false) {
                                cx.notify();
                            }
                        }),
                    );
            }
        } else if focus.is_focused(window) {
            window.blur(cx);
        }
        root.into_any_element()
    }
}
