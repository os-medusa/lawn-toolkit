// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
// Port of the toggle cases in tests/controls_test.cpp plus boundary cases.
use lawn_toolkit::ui::{
    check_box::{ButtonGroup, CheckBox, RadioButton},
    geometry::{Margins, RectF, SizeF},
    switch::Switch,
    theme::Theme,
    toggle_control::ToggleEvents,
};
use std::{cell::RefCell, rc::Rc};

#[test]
fn switch_toggles_by_pointer_and_space_not_programmatic_changes() {
    let s = Switch::new("Wi-Fi");
    let events = Rc::new(RefCell::new(vec![]));
    s.on_toggled({
        let events = events.clone();
        move |checked| events.borrow_mut().push(checked)
    });
    assert_eq!(
        s.size_hint(
            SizeF {
                width: 27.,
                height: 16.
            },
            &Theme::light()
        )
        .height,
        36.
    );
    assert!(s.pointer_press(true));
    assert!(s.pointer_release(true));
    assert!(s.key_press(true, true));
    assert!(s.key_release(true));
    s.set_checked(true);
    s.set_checked(true);
    assert_eq!(&*events.borrow(), &[true, false]);
    assert!(s.is_checked());
}
#[test]
fn padding_and_centering_match_original() {
    let theme = Theme::light();
    let check = CheckBox::default();
    let radio = RadioButton::new("Radio");
    let switch = Switch::default();
    let label = SizeF {
        width: 28.,
        height: 17.,
    };
    let bounds = SizeF {
        width: 300.,
        height: 46.,
    };
    assert_eq!(
        check.size_hint(label, &theme),
        SizeF {
            width: 28.,
            height: 28.
        }
    );
    assert_eq!(
        switch.size_hint(label, &theme),
        SizeF {
            width: 54.,
            height: 20.
        }
    );
    assert_eq!(
        switch.indicator_rect(bounds),
        RectF {
            x: 131.,
            y: 13.,
            width: 38.,
            height: 20.
        }
    );
    assert_eq!(check.indicator_rect(bounds).x, 4.);
    let old_width = radio.size_hint(label, &theme).width;
    radio.set_padding(Margins {
        left: 0.,
        top: 4.,
        right: 0.,
        bottom: 4.,
    });
    assert_eq!(radio.size_hint(label, &theme).width, old_width - 8.);
    switch.set_text("Wi-Fi");
    assert_eq!(switch.indicator_rect(bounds).x, 8.);
    switch.set_checked(true);
    assert_eq!(
        switch.handle_rect(switch.indicator_rect(bounds)),
        RectF {
            x: 28.,
            y: 15.,
            width: 16.,
            height: 16.
        }
    );
}
#[test]
fn cancelled_and_modified_input_does_not_toggle() {
    let cb = CheckBox::default();
    assert!(!cb.pointer_press(false));
    assert!(!cb.pointer_release(true));
    assert!(cb.pointer_press(true));
    cb.pointer_leave();
    assert!(cb.pointer_release(false));
    assert!(!cb.is_checked());
    assert!(!cb.key_press(true, false));
    assert!(!cb.key_release(true));
    assert!(!cb.key_press(false, true));
    assert!(cb.key_press(true, true));
    assert!(!cb.key_release(false));
    assert!(cb.is_pressed());
    cb.set_enabled(false);
    assert!(!cb.key_release(true));
    assert!(!cb.pointer_press(true));
    assert!(!cb.key_press(true, true));
    assert!(!cb.is_checked());
}
#[test]
fn radio_group_selection_order_and_quiet_programmatic_changes() {
    let group = ButtonGroup::new();
    let buttons = ["One", "Two", "Three"].map(RadioButton::new);
    for b in &buttons {
        b.set_group(Some(&group));
    }
    let events = Rc::new(RefCell::new(Vec::new()));
    for (i, b) in buttons.iter().enumerate() {
        b.on_toggled({
            let out = events.clone();
            move |on| out.borrow_mut().push(format!("toggle {i} {on}"))
        })
    }
    group.on_changed({
        let out = events.clone();
        move |i| out.borrow_mut().push(format!("group {i}"))
    });
    buttons[0].set_checked(true);
    buttons[2].pointer_press(true);
    buttons[2].pointer_release(true);
    assert!(!buttons[0].is_checked());
    assert!(buttons[2].is_checked());
    assert_eq!(group.checked_index(), 2);
    buttons[2].key_press(true, true);
    buttons[2].key_release(true);
    assert_eq!(&*events.borrow(), &["toggle 2 true", "group 2"]);
    buttons[1].set_checked(true);
    assert!(!buttons[2].is_checked());
    assert_eq!(events.borrow().len(), 2);
    assert!(group.checked_button().unwrap().same(&buttons[1]));
    buttons[1].set_checked(false);
    assert_eq!(group.checked_index(), -1);
}
#[test]
fn group_membership_moves_and_does_not_own_buttons() {
    let first = ButtonGroup::new();
    let second = ButtonGroup::new();
    let a = RadioButton::new("A");
    let b = RadioButton::new("B");
    a.set_checked(true);
    b.set_checked(true);
    first.add(&a);
    first.add(&a);
    first.add(&b);
    assert!(!a.is_checked());
    assert_eq!(first.checked_index(), 1);
    second.add(&b);
    assert_eq!(first.checked_index(), -1);
    assert_eq!(second.checked_index(), 0);
    first.remove(&b);
    b.set_checked(false);
    b.toggle();
    assert_eq!(second.checked_index(), 0);
    a.set_group(Some(&second));
    a.toggle();
    assert_eq!(second.checked_index(), 1);
    assert!(!b.is_checked());
    drop(b);
    assert_eq!(second.checked_index(), 0);
    drop(second);
    a.set_group(None);
    a.set_checked(false);
    a.toggle();
    assert!(a.is_checked());
}
