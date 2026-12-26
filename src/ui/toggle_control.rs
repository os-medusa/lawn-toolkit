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
    enabled: Cell<bool>,
    on_toggled: RefCell<Option<ToggledCallback>>,
    #[cfg(feature = "gpui-fast")]
    focus: std::cell::OnceCell<gpui::FocusHandle>,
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
            enabled: Cell::new(true),
            on_toggled: RefCell::new(None),
            #[cfg(feature = "gpui-fast")]
            focus: Default::default(),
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
    pub fn is_enabled(&self) -> bool {
        self.enabled.get()
    }
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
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

/// A user-originated model change (as opposed to a silent setter).
/// Mounted controls receive this from Base's activation callback; this
/// model does not dispatch pointer or keyboard input.
pub trait ToggleEvents: std::ops::Deref<Target = ToggleControl> {
    fn toggle(&self);
}

#[cfg(feature = "gpui-fast")]
pub(super) mod native {
    use super::ToggleEvents;
    use gpui::{App, FocusHandle};

    // The same handle is passed to Base. This is a retained host's focus
    // reference, not another focus owner or event dispatcher.
    pub(crate) fn focus<T: ToggleEvents>(widget: &T, cx: &App) -> FocusHandle {
        widget.focus.get_or_init(|| cx.focus_handle()).clone()
    }
}
