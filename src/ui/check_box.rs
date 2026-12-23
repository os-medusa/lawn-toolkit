// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of ui/check_box.{h,cpp}; radio controls live beside CheckBox upstream.
use super::{
    geometry::SizeF,
    toggle_control::{Kind, ToggleControl, ToggleEvents},
};
use std::{
    cell::RefCell,
    ops::Deref,
    rc::{Rc, Weak},
};

const INDICATOR: SizeF = SizeF {
    width: 20.0,
    height: 20.0,
};
const PADDING: f64 = 4.0;

pub struct CheckBox(ToggleControl);
impl CheckBox {
    pub fn new(text: impl Into<String>) -> Self {
        Self(ToggleControl::new(
            text.into(),
            INDICATOR,
            PADDING,
            Kind::Button,
        ))
    }
    /// Programmatic changes never call on_toggled.
    pub fn set_checked(&self, checked: bool) {
        self.checked.set(checked);
    }
}
impl Default for CheckBox {
    fn default() -> Self {
        Self::new("")
    }
}
impl Deref for CheckBox {
    type Target = ToggleControl;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl ToggleEvents for CheckBox {
    fn toggle(&self) {
        self.set_checked(!self.is_checked());
        self.emit_toggled();
    }
}

type Changed = Rc<dyn Fn(i32)>;
#[derive(Default)]
struct GroupInner {
    buttons: RefCell<Vec<Weak<RadioInner>>>,
    on_changed: RefCell<Option<Changed>>,
}
/// Cloneable handle to a group. Like the C++ raw links, membership does
/// not keep either a button or its group alive.
#[derive(Clone, Default)]
pub struct ButtonGroup(Rc<GroupInner>);

impl ButtonGroup {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn on_changed(&self, callback: impl Fn(i32) + 'static) {
        *self.0.on_changed.borrow_mut() = Some(Rc::new(callback));
    }
    fn buttons(&self) -> Vec<RadioButton> {
        let mut buttons = self.0.buttons.borrow_mut();
        buttons.retain(|b| b.strong_count() > 0);
        buttons
            .iter()
            .filter_map(Weak::upgrade)
            .map(RadioButton)
            .collect()
    }
    pub fn add(&self, button: &RadioButton) {
        if self.buttons().iter().any(|b| b.same(button)) {
            return;
        }
        if let Some(old) = button.group() {
            old.remove(button)
        }
        self.0.buttons.borrow_mut().push(Rc::downgrade(&button.0));
        *button.0.group.borrow_mut() = Rc::downgrade(&self.0);
        if button.is_checked() {
            self.checked(button, false);
        }
    }
    pub fn remove(&self, button: &RadioButton) {
        self.0
            .buttons
            .borrow_mut()
            .retain(|b| b.strong_count() > 0 && !b.ptr_eq(&Rc::downgrade(&button.0)));
        if button.0.group.borrow().ptr_eq(&Rc::downgrade(&self.0)) {
            *button.0.group.borrow_mut() = Weak::new();
        }
    }
    pub fn checked_button(&self) -> Option<RadioButton> {
        self.buttons().into_iter().find(|b| b.is_checked())
    }
    pub fn checked_index(&self) -> i32 {
        self.buttons()
            .iter()
            .position(|b| b.is_checked())
            .map_or(-1, |i| i as i32)
    }
    fn checked(&self, button: &RadioButton, by_user: bool) {
        for other in self.buttons() {
            if !other.same(button) && other.is_checked() {
                other.set_checked(false);
                #[cfg(feature = "gpui-fast")]
                if let Some(id) = other.0.view.get() {
                    button.0.redraw.borrow_mut().push(id);
                }
            }
        }
        if by_user {
            let callback = self.0.on_changed.borrow().clone();
            if let Some(cb) = callback {
                cb(self.checked_index());
            }
        }
    }
}

struct RadioInner {
    control: ToggleControl,
    group: RefCell<Weak<GroupInner>>,
    #[cfg(feature = "gpui-fast")]
    view: std::cell::Cell<Option<gpui::EntityId>>,
    #[cfg(feature = "gpui-fast")]
    redraw: RefCell<Vec<gpui::EntityId>>,
}
#[derive(Clone)]
pub struct RadioButton(Rc<RadioInner>);
impl RadioButton {
    pub fn new(text: impl Into<String>) -> Self {
        Self(Rc::new(RadioInner {
            control: ToggleControl::new(text.into(), INDICATOR, PADDING, Kind::Button),
            group: Default::default(),
            #[cfg(feature = "gpui-fast")]
            view: Default::default(),
            #[cfg(feature = "gpui-fast")]
            redraw: Default::default(),
        }))
    }
    /// Identity comparison, as for the pointer returned by checkedButton.
    pub fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    fn group(&self) -> Option<ButtonGroup> {
        self.0.group.borrow().upgrade().map(ButtonGroup)
    }
    pub fn set_group(&self, group: Option<&ButtonGroup>) {
        if let Some(group) = group {
            group.add(self)
        } else if let Some(old) = self.group() {
            old.remove(self)
        }
    }
    pub fn set_checked(&self, checked: bool) {
        if self.checked.replace(checked) == checked {
            return;
        }
        if checked && let Some(group) = self.group() {
            group.checked(self, false);
        }
    }
}
impl Default for RadioButton {
    fn default() -> Self {
        Self::new("")
    }
}
impl Deref for RadioButton {
    type Target = ToggleControl;
    fn deref(&self) -> &Self::Target {
        &self.0.control
    }
}
impl ToggleEvents for RadioButton {
    fn toggle(&self) {
        if self.is_checked() {
            return;
        }
        self.checked.set(true);
        self.emit_toggled();
        if let Some(group) = self.group() {
            group.checked(self, true);
        }
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        color_id::ColorId,
        color_provider::ColorProvider,
        toggle_control::native::{color, focus, render},
    };
    use gpui::{App, Div, Role, Window, div, prelude::*, px, svg};
    const RADIUS: f32 = 6.;
    const CHECK_SIZE: f32 = 14.;
    const RING_INSET: f32 = 3.;

    fn paint_plate(widget: &ToggleControl, radio: bool, focused: bool, cx: &App) -> Div {
        let on = widget.is_checked();
        let enabled = widget.is_enabled();
        let radius = if radio {
            INDICATOR.width as f32 / 2.
        } else {
            RADIUS
        };
        let colors = ColorProvider::current(cx);
        let c = |id| color(colors.get(id));
        let mut root = div()
            .relative()
            .flex_none()
            .size(px(20.))
            .opacity(if enabled { 1. } else { 0.45 });
        if focused {
            root = root.child(
                div()
                    .absolute()
                    .inset(px(-RING_INSET))
                    .rounded(px(radius + RING_INSET))
                    .border_2()
                    .border_color(c(ColorId::ToggleFocusRing)),
            );
        }
        root = root.child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .bg(c(if on {
                    ColorId::ToggleBackgroundChecked
                } else {
                    ColorId::ToggleBackground
                }))
                .border_1()
                .border_color(c(if on {
                    ColorId::ToggleBorderChecked
                } else {
                    ColorId::ToggleBorder
                })),
        );
        if !radio {
            root = root.child(
                div()
                    .absolute()
                    .inset(px(1.))
                    .rounded(px(radius - 1.))
                    .border_1()
                    .border_color(c(if on {
                        ColorId::CheckBoxInnerEdgeChecked
                    } else {
                        ColorId::CheckBoxInnerEdge
                    })),
            );
            if on {
                let offset = (INDICATOR.width as f32 - CHECK_SIZE) / 2.;
                root = root.child(
                    svg()
                        .data(include_bytes!("../../data/icons/check.svg"))
                        .absolute()
                        .left(px(offset))
                        .top(px(offset))
                        .size(px(CHECK_SIZE))
                        .text_color(if enabled {
                            c(ColorId::ToggleMark)
                        } else {
                            color(colors.theme().disabled_text)
                        }),
                );
            }
        } else if on {
            root = root.child(
                div()
                    .absolute()
                    .left(px(6.))
                    .top(px(6.))
                    .size(px(8.))
                    .rounded(px(4.))
                    .bg(c(ColorId::ToggleMark)),
            );
        }
        root
    }
    impl gpui::Focusable for CheckBox {
        fn focus_handle(&self, cx: &App) -> gpui::FocusHandle {
            focus(self, cx)
        }
    }
    impl gpui::Focusable for RadioButton {
        fn focus_handle(&self, cx: &App) -> gpui::FocusHandle {
            focus(self, cx)
        }
    }
    impl Render for CheckBox {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let focused = self.is_enabled()
                && focus(self, cx).is_focused(window)
                && window.last_input_was_keyboard();
            let indicator = paint_plate(self, false, focused, cx);
            render(self, indicator, Role::CheckBox, window, cx)
        }
    }
    impl Render for RadioButton {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.0.view.set(Some(cx.entity_id()));
            for id in self.0.redraw.borrow_mut().drain(..) {
                App::notify(cx, id);
            }
            let focused = self.is_enabled()
                && focus(self, cx).is_focused(window)
                && window.last_input_was_keyboard();
            let indicator = paint_plate(self, true, focused, cx);
            render(self, indicator, Role::RadioButton, window, cx)
        }
    }
}
