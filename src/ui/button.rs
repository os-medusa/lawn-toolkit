// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The standard Cutefish push button. GPUI clients subscribe to ButtonClicked.
use super::{
    geometry::SizeF,
    label::{Label, TextAlignment},
    theme::Theme,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ButtonClicked;

pub struct Button {
    label: Label,
    enabled: bool,
    hovered: bool,
    pressed: bool,
}
#[cfg(any(test, feature = "gpui-fast"))]
use super::color_id::ColorId;

#[cfg(any(test, feature = "gpui-fast"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum KeyResult {
    Ignored,
    Consumed,
    Click,
}
impl Button {
    pub fn new(text: impl Into<String>) -> Self {
        let mut label = Label::new(text);
        label.set_text_alignment(TextAlignment::Center);
        label.set_vertically_centered(true);
        label.set_fades_when_disabled(false);
        Self {
            label,
            enabled: true,
            hovered: false,
            pressed: false,
        }
    }
    pub fn text(&self) -> &str {
        self.label.text()
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.label.set_text(text);
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.label.set_enabled(enabled);
        if !enabled {
            self.pressed = false;
            self.hovered = false;
        }
    }
    #[cfg(any(test, feature = "gpui-fast"))]
    fn background_id(&self) -> ColorId {
        if self.enabled && self.pressed {
            ColorId::ButtonBackgroundPressed
        } else if self.enabled && self.hovered {
            ColorId::ButtonBackgroundHovered
        } else {
            ColorId::ButtonBackground
        }
    }
    pub fn size_for_label(size: SizeF, theme: &Theme) -> SizeF {
        SizeF {
            width: 64.0_f64.max(size.width + 2.0 * theme.large_spacing),
            height: 32.0_f64.max(size.height + 2.0 * theme.small_spacing),
        }
    }
    #[cfg(any(test, feature = "gpui-fast"))]
    fn press(&mut self) {
        if self.enabled {
            self.pressed = true;
        }
    }
    #[cfg(any(test, feature = "gpui-fast"))]
    fn release(&mut self, inside: bool) -> bool {
        let was_pressed = self.pressed;
        self.pressed = false;
        self.enabled && inside && was_pressed
    }
    #[cfg(any(test, feature = "gpui-fast"))]
    fn key_press(&mut self, key: &str, modified: bool) -> KeyResult {
        if !self.enabled || modified {
            return KeyResult::Ignored;
        }
        match key {
            "space" => {
                self.press();
                KeyResult::Consumed
            }
            "enter" | "return" | "kp_enter" => KeyResult::Click,
            _ => KeyResult::Ignored,
        }
    }
    #[cfg(any(test, feature = "gpui-fast"))]
    fn key_release(&mut self, key: &str) -> KeyResult {
        if key == "space" && self.release(true) {
            KeyResult::Click
        } else {
            KeyResult::Ignored
        }
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::color_provider::ColorProvider;
    use gpui::{
        AccessibleAction, App, Context, EventEmitter, MouseButton, Render, Rgba, Role, Window, div,
        prelude::*, px,
    };

    impl EventEmitter<ButtonClicked> for Button {}
    impl Button {
        pub fn size_hint(&self, window: &Window, cx: &App) -> SizeF {
            Self::size_for_label(self.label.size_hint(window, cx), Theme::current(cx))
        }
    }
    impl Render for Button {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let provider = ColorProvider::current(cx);
            let theme = provider.theme();
            let hint = self.size_hint(window, cx);
            let stroke = 1.0 / window.scale_factor();
            let focus = Rgba::from(provider.get(ColorId::ButtonFocusRing));
            let label = self.label.element_with_color(
                (!self.enabled).then_some(theme.disabled_text),
                window,
                cx,
            );
            let el = div()
                .id("button")
                .role(Role::Button)
                .aria_label(self.text().to_owned())
                .aria_disabled(!self.enabled)
                .w(px(hint.width as f32))
                .h(px(hint.height as f32))
                .flex()
                .flex_col()
                .justify_center()
                .rounded(px(theme.medium_radius as f32))
                .border(px(stroke))
                .border_color(gpui::transparent_black())
                .px(px((theme.large_spacing as f32 - stroke).max(0.0)))
                .bg(Rgba::from(provider.get(self.background_id())))
                .child(label);
            if !self.enabled {
                return el;
            }
            let entity = cx.weak_entity();
            el.tab_index(0)
                .focus_visible(move |s| s.border_color(focus))
                .on_hover(cx.listener(|s, hovered, _, cx| {
                    s.hovered = *hovered;
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.press();
                        cx.notify();
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        if s.release(true) {
                            cx.emit(ButtonClicked);
                        }
                        cx.notify();
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        if s.pressed {
                            s.release(false);
                            cx.notify();
                        }
                    }),
                )
                .on_key_down(cx.listener(|s, e: &gpui::KeyDownEvent, _, cx| {
                    let action = s.key_press(&e.keystroke.key, e.keystroke.modifiers.modified());
                    if action != KeyResult::Ignored {
                        if action == KeyResult::Click {
                            cx.emit(ButtonClicked);
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .on_key_up(cx.listener(|s, e: &gpui::KeyUpEvent, _, cx| {
                    if s.key_release(&e.keystroke.key) == KeyResult::Click {
                        cx.emit(ButtonClicked);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .on_a11y_action(AccessibleAction::Click, move |_, _, cx| {
                    let _ = entity.update(cx, |button, cx| {
                        if button.enabled {
                            cx.emit(ButtonClicked);
                        }
                    });
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn click_only_when_released_inside_after_left_press() {
        let mut b = Button::new("Open");
        assert!(!b.release(true));
        b.press();
        assert!(!b.release(false));
        b.press();
        assert!(b.release(true));
        assert!(!b.release(true));
    }
    #[test]
    fn enter_activates_on_press_but_space_on_release() {
        let mut b = Button::new("Open");
        assert_eq!(b.key_press("space", true), KeyResult::Ignored);
        assert_eq!(b.key_release("space"), KeyResult::Ignored);
        assert_eq!(b.key_press("enter", false), KeyResult::Click);
        assert_eq!(b.key_release("enter"), KeyResult::Ignored);
        assert_eq!(b.key_press("space", false), KeyResult::Consumed);
        assert_eq!(b.key_release("space"), KeyResult::Click);
    }
    #[test]
    fn disabled_buttons_do_not_activate_or_highlight() {
        let mut b = Button::new("Open");
        b.hovered = true;
        assert_eq!(b.background_id(), ColorId::ButtonBackgroundHovered);
        b.press();
        assert_eq!(b.background_id(), ColorId::ButtonBackgroundPressed);
        b.set_enabled(false);
        assert_eq!(b.background_id(), ColorId::ButtonBackground);
        b.press();
        assert!(!b.release(true));
        assert_eq!(b.key_press("enter", false), KeyResult::Ignored);
    }
    #[test]
    fn minimum_and_padded_hint_match_upstream() {
        let theme = Theme::light();
        assert_eq!(
            Button::size_for_label(SizeF::default(), &theme),
            SizeF {
                width: 64.,
                height: 32.
            }
        );
        assert_eq!(
            Button::size_for_label(
                SizeF {
                    width: 64.,
                    height: 22.
                },
                &theme
            ),
            SizeF {
                width: 88.,
                height: 34.
            }
        );
    }
}
