// SPDX-License-Identifier: BSD-3-Clause
//! Native interaction contract for the existing Lawn push button. Keep this
//! as the independent acceptance gate for any future Base migration.
#![cfg(feature = "gpui-test-support")]
use gpui::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, MouseButton, ParentElement, Render, Styled, TestApp, Window, div, point, px,
};
use lawn_toolkit::ui::{
    self,
    button::{Button, ButtonClicked},
};
use std::{cell::Cell, rc::Rc};
struct Host {
    button: Entity<Button>,
    clicks: Rc<Cell<usize>>,
    parent_enters: Rc<Cell<usize>>,
    parent_presses: Rc<Cell<usize>>,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let enters = self.parent_enters.clone();
        let presses = self.parent_presses.clone();
        div()
            .id("button-contract-host")
            .size_full()
            .p(px(10.))
            .on_key_down(move |e, _, _| {
                if !e.keystroke.modifiers.modified()
                    && matches!(e.keystroke.key.as_str(), "enter" | "return" | "kp_enter")
                {
                    enters.set(enters.get() + 1);
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                presses.set(presses.get() + 1)
            })
            .child(self.button.clone())
    }
}
fn down(k: &'static str) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke::parse(k).unwrap(),
        is_held: false,
        prefer_character_input: false,
    }
}
fn up(k: &'static str) -> KeyUpEvent {
    KeyUpEvent {
        keystroke: Keystroke::parse(k).unwrap(),
    }
}
#[test]
fn lawn_button_native_key_phases_pointer_pairing_and_disabled_passthrough() {
    use MouseButton::*;
    let mut app = TestApp::new();
    app.update(ui::init);
    let clicks = Rc::new(Cell::new(0));
    let enters = Rc::new(Cell::new(0));
    let presses = Rc::new(Cell::new(0));
    let mut win = app.open_window(|_, cx| {
        let button = cx.new(|_| Button::new("Apply"));
        let hits = clicks.clone();
        cx.subscribe(&button, move |_, _, _: &ButtonClicked, _| {
            hits.set(hits.get() + 1)
        })
        .detach();
        Host {
            button,
            clicks: clicks.clone(),
            parent_enters: enters.clone(),
            parent_presses: presses.clone(),
        }
    });
    win.draw();
    let inside = point(px(36.), px(25.));
    let outside = point(px(180.), px(90.));
    win.simulate_mouse_move(inside);
    win.simulate_mouse_down(inside, Right);
    win.simulate_mouse_up(inside, Right);
    assert_eq!(clicks.get(), 0);
    win.simulate_mouse_down(inside, Left);
    win.simulate_mouse_down(inside, Right);
    win.simulate_mouse_up(inside, Right);
    assert_eq!(clicks.get(), 0);
    win.simulate_mouse_up(inside, Left);
    assert_eq!(clicks.get(), 1);
    win.simulate_mouse_down(inside, Left);
    win.simulate_mouse_move(outside);
    win.simulate_mouse_up(outside, Left);
    assert_eq!(clicks.get(), 1);
    // Use the actual native tab stop, without assuming a hosting dialog.
    win.update(|_, w, cx| {
        w.blur(cx);
    });
    win.draw();
    win.update(|_, w, cx| {
        w.focus_next(cx);
        assert!(w.focused(cx).is_some());
    });
    win.draw();
    for (i, k) in ["enter", "return", "kp_enter"].into_iter().enumerate() {
        win.simulate_event(down(k));
        assert_eq!(clicks.get(), i + 2);
        win.simulate_event(up(k));
        assert_eq!(clicks.get(), i + 2);
    }
    assert_eq!(enters.get(), 0);
    win.simulate_event(down("ctrl-enter"));
    win.simulate_event(up("ctrl-enter"));
    assert_eq!(clicks.get(), 4);
    win.simulate_event(down("space"));
    assert_eq!(clicks.get(), 4);
    win.simulate_event(up("space"));
    assert_eq!(clicks.get(), 5);
    win.simulate_event(down("space"));
    win.update(|h, _, cx| {
        h.button.update(cx, |b, cx| {
            b.set_enabled(false);
            cx.notify();
        })
    });
    win.draw();
    win.simulate_event(up("space"));
    assert_eq!(clicks.get(), 5);
    win.simulate_mouse_move(inside);
    let parent_before = presses.get();
    win.simulate_click(inside, Left);
    assert_eq!(presses.get(), parent_before + 1);
    assert_eq!(clicks.get(), 5);
    win.update(|h, _, cx| {
        h.button.update(cx, |b, cx| {
            b.set_enabled(true);
            cx.notify();
        })
    });
    win.draw();
    win.simulate_click(inside, Left);
    assert_eq!(clicks.get(), 6);
    assert_eq!(win.read(|h, _| h.clicks.get()), 6);
}
