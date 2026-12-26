// SPDX-License-Identifier: BSD-3-Clause
//! The existing toggle controls own Space, not a parent's default Enter.
//! Use actual GPUI key and pointer dispatch, not only model methods.
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AnyElement, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    KeyUpEvent, Keystroke, MouseButton, ParentElement, Render, Styled, TestApp, Window,
    WindowBounds, WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    check_box::{CheckBox, RadioButton},
    switch::Switch,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy, Debug)]
enum Kind {
    Check,
    Radio,
    Switch,
}

enum Toggle {
    Check(Entity<CheckBox>),
    Radio(Entity<RadioButton>),
    Switch(Entity<Switch>),
}
impl Toggle {
    fn new(kind: Kind, changed: Rc<RefCell<Vec<bool>>>, cx: &mut gpui::App) -> Self {
        match kind {
            Kind::Check => Self::Check(cx.new(|_| {
                let c = CheckBox::new("Choice");
                c.on_toggled(move |v| changed.borrow_mut().push(v));
                c
            })),
            Kind::Radio => Self::Radio(cx.new(|_| {
                let c = RadioButton::new("Choice");
                c.on_toggled(move |v| changed.borrow_mut().push(v));
                c
            })),
            Kind::Switch => Self::Switch(cx.new(|_| {
                let c = Switch::new("Choice");
                c.on_toggled(move |v| changed.borrow_mut().push(v));
                c
            })),
        }
    }
    fn view(&self) -> AnyElement {
        match self {
            Self::Check(e) => e.clone().into_any_element(),
            Self::Radio(e) => e.clone().into_any_element(),
            Self::Switch(e) => e.clone().into_any_element(),
        }
    }
    fn reset(&self, cx: &mut gpui::App) {
        match self {
            Self::Check(e) => e.update(cx, |c, cx| {
                c.set_checked(false);
                cx.notify();
            }),
            Self::Radio(e) => e.update(cx, |c, cx| {
                c.set_checked(false);
                cx.notify();
            }),
            Self::Switch(e) => e.update(cx, |c, cx| {
                c.set_checked(false);
                cx.notify();
            }),
        }
    }
    fn disable(&self, cx: &mut gpui::App) {
        match self {
            Self::Check(e) => e.update(cx, |c, cx| {
                c.set_enabled(false);
                cx.notify();
            }),
            Self::Radio(e) => e.update(cx, |c, cx| {
                c.set_enabled(false);
                cx.notify();
            }),
            Self::Switch(e) => e.update(cx, |c, cx| {
                c.set_enabled(false);
                cx.notify();
            }),
        }
    }
}

struct Host {
    control: Toggle,
    confirmations: Rc<Cell<usize>>,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let confirmations = self.confirmations.clone();
        // Reproduce the native ConfirmDialog parent key policy without
        // closing this independent probe's window. ConfirmDialog itself does
        // not currently expose an arbitrary child-content slot.
        div()
            .size_full()
            .on_key_down(move |e: &KeyDownEvent, w, cx| {
                if !w.default_prevented() && !e.keystroke.modifiers.modified()
                    && matches!(e.keystroke.key.as_str(), "enter" | "return" | "kp_enter")
                {
                    confirmations.set(confirmations.get() + 1);
                    cx.stop_propagation();
                }
            })
            .child(self.control.view())
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(250.), px(90.)),
        ))),
        ..Default::default()
    }
}
fn down(key: &'static str) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held: false,
        prefer_character_input: false,
    }
}
fn up(key: &'static str) -> KeyUpEvent {
    KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    }
}

#[test]
fn base_toggles_own_enter_and_space_but_not_return_aliases() {
    for kind in [Kind::Check, Kind::Radio, Kind::Switch] {
        let mut app = TestApp::new();
        app.update(ui::init);
        let changes = Rc::new(RefCell::new(Vec::new()));
        let confirmations = Rc::new(Cell::new(0));
        let mut w = app.open_window_with_options(frame(), |_, cx| Host {
            control: Toggle::new(kind, changes.clone(), cx),
            confirmations: confirmations.clone(),
        });
        w.draw();
        // Acquire the same focus as the normal user interaction, then reset
        // programmatically. The programmatic update must not emit.
        w.simulate_click(point(px(12.), px(12.)), MouseButton::Left);
        assert_eq!(changes.borrow().as_slice(), &[true], "{kind:?}");
        w.update(|h, w, cx| {
            assert!(w.focused(cx).is_some(), "{kind:?}");
            h.control.reset(cx);
        });
        w.draw();
        assert_eq!(changes.borrow().as_slice(), &[true], "{kind:?}");
        changes.borrow_mut().clear();

        w.simulate_event(down("enter"));
        assert_eq!(confirmations.get(), 0);
        assert!(changes.borrow().is_empty());
        w.simulate_event(up("enter"));
        assert_eq!(changes.borrow().as_slice(), &[true]);
        w.update(|h, _, cx| h.control.reset(cx));
        w.draw();
        changes.borrow_mut().clear();
        for (i, key) in ["return", "kp_enter"].into_iter().enumerate() {
            w.simulate_event(down(key));
            assert_eq!(confirmations.get(), i + 1, "{kind:?} {key}");
            w.simulate_event(up(key));
            assert!(changes.borrow().is_empty(), "{kind:?} {key}");
        }
        w.simulate_event(down("space"));
        assert!(changes.borrow().is_empty());
        w.simulate_event(up("space"));
        assert_eq!(changes.borrow().as_slice(), &[true]);
        assert_eq!(confirmations.get(), 2);
        w.update(|h, _, cx| h.control.disable(cx));
        w.draw();
        assert!(w.update(|_, w, cx| w.focused(cx).is_some()));
        w.simulate_event(down("space"));
        w.simulate_event(up("space"));
        assert_eq!(changes.borrow().as_slice(), &[true]);
    }
}
