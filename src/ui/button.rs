// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Retained label/event adapter for entity-backed toolkit hosts. New views use
//! the Base-owned element returned by `ui::controls::button`.
use super::{
    geometry::SizeF,
    label::{Label, TextAlignment},
    theme::Theme,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ButtonClicked;

/// Cutefish layout hint (logical pixels), also used in renderer-free builds.
pub fn size_for_label(size: SizeF, theme: &Theme) -> SizeF {
    SizeF {
        width: 64.0_f64.max(size.width + 2.0 * theme.large_spacing),
        height: 32.0_f64.max(size.height + 2.0 * theme.small_spacing),
    }
}

pub struct Button {
    label: Label,
    enabled: bool,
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
    }
    pub fn size_for_label(size: SizeF, theme: &Theme) -> SizeF {
        size_for_label(size, theme)
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{App, Context, EventEmitter, Render, Window, prelude::*};

    impl EventEmitter<ButtonClicked> for Button {}
    impl Button {
        pub fn size_hint(&self, window: &Window, cx: &App) -> SizeF {
            Self::size_for_label(self.label.size_hint(window, cx), Theme::current(cx))
        }
    }
    impl Render for Button {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let entity = cx.weak_entity();
            super::super::controls::button_for_label("button", &self.label, !self.enabled, window, cx)
                .on_click(move |_, _, cx| {
                    let _ = entity.update(cx, |_, cx| cx.emit(ButtonClicked));
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
